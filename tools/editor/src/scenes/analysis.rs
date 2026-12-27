use super::*;
use bmp_formats::tore::SceneObject;
use std::collections::BTreeSet;
const CONTACT: Color32 = Color32::from_rgb(77, 226, 181);
const JUMP: Color32 = Color32::from_rgb(255, 117, 99);
const BALL: Color32 = Color32::from_rgb(255, 216, 100);
fn ball(f: &Frame) -> Option<&SceneObject> {
    f.objects.iter().find(|o| matches!(o.sprite, 142..=144))
}
fn path(sc: &Scene) -> Vec<Option<(u16, u8)>> {
    sc.frames
        .iter()
        .map(|f| ball(f).map(|o| (o.x, o.y)))
        .collect()
}
pub(super) fn steps(sc: &Scene) -> Vec<Option<f32>> {
    let mut last = None;
    path(sc)
        .into_iter()
        .map(|pt| {
            let prev = last;
            last = pt;
            pt.zip(prev)
                .map(|((x, y), (a, b))| (x as f32 - a as f32).hypot(y as f32 - b as f32))
        })
        .collect()
}
#[derive(Default)]
pub(super) struct Pool {
    pub frames: usize,
    pub valid: usize,
    pub paths: usize,
    counts: BTreeMap<String, usize>,
    copies: Vec<String>,
    missing: Vec<String>,
    invalid: Vec<String>,
}
impl Pool {
    pub fn read(names: &[String], entries: &BTreeMap<String, Vec<u8>>) -> Self {
        let mut pool = Self::default();
        let mut sequences = BTreeMap::<&[u8], Vec<&str>>::new();
        let mut paths = BTreeSet::new();
        let mut seen = BTreeSet::new();
        for name in names {
            let short = name.rsplit('/').next().unwrap();
            let raw = &entries[name];
            let Some(sc) = tore::parse_scene(raw).ok().filter(|s| !s.frames.is_empty()) else {
                pool.invalid.push(short.to_owned());
                continue;
            };
            seen.insert(short.to_ascii_uppercase());
            *pool
                .counts
                .entry(short.rsplit('.').next().unwrap().to_ascii_uppercase())
                .or_default() += 1;
            pool.valid += 1;
            pool.frames += sc.frames.len();
            let line = path(&sc);
            if line.iter().any(Option::is_some) {
                paths.insert(line);
            }
            // Exclude the signature, sound triggers, author and trailing bytes.
            sequences
                .entry(&raw[17..17 + 164 * sc.frames.len()])
                .or_default()
                .push(short);
        }
        pool.paths = paths.len();
        pool.copies = sequences
            .values()
            .filter(|g| g.len() > 1)
            .map(|g| g.join(" = "))
            .collect();
        if let Some(a) = entries
            .iter()
            .find(|(k, _)| k.rsplit('/').next().unwrap().eq_ignore_ascii_case("ANZAHL"))
            .and_then(|(_, v)| tore::parse_anzahl(v).ok())
        {
            for (suffix, end) in [
                ("", i32::from(a.max_scene)),
                ("E", a.e_count),
                ("J", a.j_count),
            ] {
                for i in 2..=end.min(255) {
                    for t in ["T", "V"] {
                        let n = format!("{i}.{t}{suffix}");
                        if !seen.contains(&n) {
                            pool.missing.push(n)
                        }
                    }
                }
            }
        }
        pool
    }
    pub fn ui(&self, ui: &mut Ui, l: Lang) {
        ui.strong(format!(
            "{} · {}",
            l.t("Szenenpool|Scene pool|Archivio"),
            self.valid
        ));
        ui.label(format!(
            "{} {} · {} {}",
            self.frames,
            l.t("Bilder|frames|frame"),
            self.paths,
            l.t("Ballwege|paths|traiettorie")
        ));
        ui.horizontal_wrapped(|ui| {
            for k in ["T", "V", "TE", "VE", "TJ", "VJ"] {
                ui.monospace(format!(
                    "{k} {}",
                    self.counts.get(k).copied().unwrap_or_default()
                ));
            }
        });
        ui.collapsing(l.t("Pool prüfen|Audit pool|Verifica"),|ui|{
            ui.small(l.t("Dateien, keine Spielhäufigkeiten.|Files, not play frequencies.|File, non frequenze in partita."));
            for (label,list) in [(l.t("Gleiche Bildfolgen|Identical frames|Sequenze identiche"),&self.copies),(l.t("Fehlend|Missing|Mancanti"),&self.missing),(l.t("Defekt|Invalid|Non valide"),&self.invalid)]{
                ui.label(format!("{label} · {}",list.len()));
                if !list.is_empty(){ui.small(list.join(", "));}
            }
        });
    }
}
pub(super) struct Analysis {
    pub pool: Pool,
    pub ghosts: bool,
    pub film: bool,
    pub stills: BTreeMap<usize, egui::TextureHandle>,
    pub trails: bool,
    limit: f32,
}
impl Default for Analysis {
    fn default() -> Self {
        Self {
            pool: Pool::default(),
            ghosts: false,
            film: false,
            stills: Default::default(),
            trails: true,
            limit: 12.,
        }
    }
}
impl SceneEditorState {
    pub(super) fn timeline(&mut self, ui: &mut Ui, l: Lang) {
        let (Some(s), Some(pb)) = (&self.current, &self.playback) else {
            return;
        };
        let count = s.frames.len();
        let distances = steps(s);
        let mut seek = None;

        ui.horizontal_wrapped(|ui| {
            ui.checkbox(
                &mut self.analysis.film,
                l.t("Filmstreifen|Filmstrip|Pellicola"),
            );
            ui.checkbox(&mut self.analysis.trails, l.t("Spuren|Paths|Tracce"));
            ui.checkbox(
                &mut self.analysis.ghosts,
                l.t("Nachbarbilder|Ghosts|Fotogrammi vicini"),
            );
            ui.add(
                egui::DragValue::new(&mut self.analysis.limit)
                    .range(1..=99)
                    .prefix("≥ ")
                    .suffix(" px"),
            );
            for (colour, label, events) in [
                (
                    JUMP,
                    l.t("Sprünge|Jumps|Salti"),
                    (0..count)
                        .filter(|&i| distances[i].is_some_and(|d| d >= self.analysis.limit))
                        .collect::<Vec<_>>(),
                ),
                (
                    CONTACT,
                    l.t("Kontakte|Contacts|Contatti"),
                    (0..count).filter(|&i| pb.contact(i).is_some()).collect(),
                ),
            ] {
                if ui
                    .add_enabled(
                        !events.is_empty(),
                        egui::Button::new(
                            RichText::new(format!("{label} {}  ›", events.len())).color(colour),
                        ),
                    )
                    .clicked()
                {
                    seek = events
                        .iter()
                        .copied()
                        .find(|&i| i > self.frame_idx)
                        .or_else(|| events.first().copied())
                }
            }
            ui.colored_label(theme::HD_SKY, l.t("Ton|Sound|Audio"));
        });
        let (r, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), 45.), Sense::click_and_drag());
        let p = ui.painter_at(r);
        let w = r.width() / count as f32;
        let mut prev = None;
        for i in 0..count {
            let x = r.left() + w * (i as f32 + 0.5);
            let col = if i == self.frame_idx {
                theme::BORDER_ACCENT
            } else {
                theme::BG_INPUT
            };
            p.rect_filled(
                Rect::from_center_size(pos2(x, r.center().y), vec2((w - 1.).max(1.), r.height())),
                1.,
                col,
            );
            if let Some(o) = ball(&s.frames[i]) {
                let pt = pos2(x, r.top() + 10. + o.y.min(76) as f32 * 0.22);
                if let Some(last) = prev {
                    p.line_segment([last, pt], Stroke::new(1., BALL));
                }
                p.circle_filled(pt, 1.7, BALL);
                prev = Some(pt);
            } else {
                prev = None;
            }
            if pb.contact(i).is_some() {
                p.circle_filled(pos2(x, r.top() + 5.), 3., CONTACT);
            }
            if distances[i].is_some_and(|d| d >= self.analysis.limit) {
                p.circle_filled(pos2(x, r.top() + 30.), 3., JUMP);
            }
            if s.sound_frames.contains(&(i as u8)) {
                p.line_segment(
                    [pos2(x - 2., r.bottom() - 2.), pos2(x + 2., r.bottom() - 2.)],
                    Stroke::new(3., theme::HD_SKY),
                );
            }
            if i == self.frame_idx
                || (i.abs_diff(self.frame_idx) as f32 * w > 21.
                    && (i == 0 || (i + 1) % ((30. / w).ceil() as usize).max(1) == 0))
            {
                p.text(
                    pos2(x.clamp(r.left() + 10., r.right() - 10.), r.bottom() - 7.),
                    egui::Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    egui::FontId::monospace(10.),
                    Color32::WHITE,
                );
            }
        }
        if let Some(pt) = resp.interact_pointer_pos().or(resp.hover_pos()) {
            let i = (((pt.x - r.left()) / w) as usize).min(count - 1);
            if resp.clicked() || resp.dragged() {
                seek = Some(i)
            }
            let kind = match pb.contact(i) {
                Some((true, _)) => l.t("Kopfball|Header|Colpo di testa"),
                Some(_) => l.t("Fußkontakt|Kick|Calcio"),
                None => "",
            };
            resp.on_hover_text(format!(
                "#{}   Δ {}   {}   ♫ {:?}",
                i + 1,
                distances[i].map_or("–".into(), |d| format!("{d:.1} px")),
                kind,
                s.sounds_at(i as u8)
            ));
        }
        if self.analysis.film && !self.playing {
            let shown = count.min(7);
            let start = self.frame_idx.saturating_sub(3).min(count - shown);
            let width = (ui.available_width() / shown as f32).min(146.);
            let mut built = false;
            self.analysis
                .stills
                .retain(|i, _| i.abs_diff(self.frame_idx) < 12);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                for i in start..start + shown {
                    let (cell, hit) =
                        ui.allocate_exact_size(vec2(width, width * 96. / 182.), Sense::click());
                    if hit.clicked() {
                        seek = Some(i)
                    }
                    if !built && !self.analysis.stills.contains_key(&i) {
                        let pix = self.preview.pack.render(|| pb.still(i));
                        let rgba = image::RgbaImage::from_raw(728, 384, pix.take()).unwrap();
                        let thumb = image::imageops::resize(
                            &rgba,
                            182,
                            96,
                            image::imageops::FilterType::Triangle,
                        );
                        self.analysis.stills.insert(
                            i,
                            ui.ctx().load_texture(
                                "scene_still",
                                egui::ColorImage::from_rgba_unmultiplied([182, 96], &thumb),
                                egui::TextureOptions::LINEAR,
                            ),
                        );
                        built = true;
                        ui.ctx().request_repaint();
                    }
                    let p = ui.painter();
                    if let Some(t) = self.analysis.stills.get(&i) {
                        p.image(
                            t.id(),
                            cell.shrink(2.),
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    }
                    p.rect_filled(
                        Rect::from_min_size(cell.min, vec2(23., 14.)),
                        1.,
                        theme::BG_INPUT,
                    );
                    p.text(
                        cell.min + vec2(2., 1.),
                        egui::Align2::LEFT_TOP,
                        (i + 1).to_string(),
                        egui::FontId::monospace(11.),
                        Color32::WHITE,
                    );
                    if i == self.frame_idx || hit.hovered() {
                        p.rect_stroke(
                            cell.shrink(1.),
                            1.,
                            Stroke::new(2., BALL),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            });
        }
        if let Some(i) = seek {
            self.frame_idx = i;
            self.playing = false;
            self.sub_phase = 0.;
            ui.ctx().request_repaint();
        }
    }
}

pub(super) fn center(o: &SceneObject, mirror: bool) -> Pos2 {
    let (pivot, dx, dy) = if o.sprite >= 142 {
        (314., 2.5, 4.5)
    } else {
        (306., 6., 5.5)
    };
    let x = o.x as f32;
    pos2(
        (if mirror { (pivot - x).max(0.) } else { x }) + dx,
        o.y as f32 + tore::PITCH_TOP as f32 + dy,
    )
}
pub(super) fn camera(f: &Frame, mirror: bool, hd: bool) -> egui::Vec2 {
    let x = if mirror {
        137u8.saturating_sub(f.camera_x)
    } else {
        f.camera_x
    };
    vec2(
        if hd { x.min(138) } else { x } as f32,
        if hd { f.camera_y.min(16) } else { f.camera_y } as f32,
    )
}
pub(super) struct Overlay<'a> {
    pub scene: &'a Scene,
    pub index: usize,
    pub tracks: &'a [[Option<usize>; 27]],
    pub mirror: bool,
    pub options: &'a Analysis,
    pub ghosts: &'a [egui::TextureHandle],
}
impl Overlay<'_> {
    pub fn draw(&self, p: &egui::Painter, r: Rect, selected: usize, hd: bool) {
        let n = self.index;
        let cam = camera(&self.scene.frames[n], self.mirror, hd);
        let point =
            |o: &SceneObject| r.min + (center(o, self.mirror) - cam).to_vec2() * r.width() / 182.;
        if self.options.ghosts {
            if hd {
                for t in self.ghosts {
                    p.image(
                        t.id(),
                        r,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::from_white_alpha(78),
                    );
                }
            } else {
                for i in [n.wrapping_sub(1), n + 1] {
                    if let Some(f) = self.scene.frames.get(i) {
                        for o in &f.objects {
                            if o.sprite < 145 {
                                p.circle_filled(
                                    point(o),
                                    if o.sprite < 142 { 4. } else { 2. },
                                    Color32::from_white_alpha(90),
                                );
                            }
                        }
                    }
                }
            }
        }
        if !self.options.trails {
            return;
        }
        let id = self.tracks[n][selected];
        for player in [false, true] {
            let mut last = None;
            let colour = if player { CONTACT } else { BALL };
            for i in n.saturating_sub(8)..=(n + 8).min(self.scene.frames.len() - 1) {
                let f = &self.scene.frames[i];
                let o = if player {
                    id.and_then(|k| self.tracks[i].iter().position(|v| *v == Some(k)))
                        .map(|k| &f.objects[k])
                } else {
                    ball(f)
                };
                let Some(o) = o else {
                    last = None;
                    continue;
                };
                let q = point(o);
                if let Some(a) = last {
                    if q.distance(a) < 48. * r.width() / 182. {
                        p.line_segment(
                            [a, q],
                            Stroke::new(1.6, colour.gamma_multiply(if i > n { 0.6 } else { 1. })),
                        );
                    }
                }
                p.circle_filled(q, if i == n { 3. } else { 1.7 }, colour);
                last = Some(q);
            }
        }
    }
}
pub(super) fn shift_sounds(scene: &mut Scene, at: usize, insert: bool) {
    for cue in &mut scene.sound_frames {
        let i = *cue as usize;
        if i < at || i >= scene.frames.len() {
            continue;
        }
        *cue = if insert {
            *cue + 1
        } else if i == at {
            255
        } else {
            *cue - 1
        };
    }
}
