//! BMP 2.0 Scene Editor wired to `assets/General/scenes.zip` and optional Classic scenes
//! (`assets/Classic/*.zip` / `settings.ini`), featuring the REAL BMP 2.0 Pixel-HD 2.0 engine
//! (`crates/bmp/src/hd/pixel2`) and real Classic VGA renderer, inspired by `Spielszenen-Debug`.

mod analysis;
mod preview;
#[cfg(test)]
mod tests;

use anyhow::{Result, ensure};
use bmp_formats::{
    pal,
    tore::{self, Bitmap, Frame, Scene, blit_opaque, blit_transparent},
    vga,
};
use bmp_game::scene_kits::{self, KIT_COLOUR_FIRST};
use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    assets_io::{active_classic_archive, read_zip_entries, save_zip_file_checked},
    hd::pixel2::{Competition, Playback, Venue, Weather},
    i18n::Lang,
    packages::Package,
    theme,
};

struct ClassicStage {
    pitch: Bitmap,
    sprites: Bitmap,
    goals: Bitmap,
    dac: [[u8; 3]; 256],
}

impl ClassicStage {
    fn from_classic_zip(zip_path: &Path) -> Option<Self> {
        let raw = fs::read(zip_path).ok()?;
        let entries = read_zip_entries(&raw).ok()?;
        let find = |needle: &str| -> Option<&Vec<u8>> {
            let n_up = needle.to_ascii_uppercase();
            entries
                .iter()
                .find(|(k, _)| k.to_ascii_uppercase().ends_with(&n_up))
                .map(|(_, v)| v)
        };
        let load_vga = |name: &str| -> Option<Bitmap> {
            if let Some(bytes) = find(&format!("interface/0{}.png", &name[..2])) {
                let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
                    .read_info()
                    .ok()?;
                if reader.info().color_type != png::ColorType::Indexed
                    || reader.info().bit_depth != png::BitDepth::Eight
                {
                    return None;
                }
                let mut pixels = vec![0; reader.output_buffer_size()];
                let info = reader.next_frame(&mut pixels).ok()?;
                return Some(Bitmap::from_pixels(
                    info.width.try_into().ok()?,
                    info.height.try_into().ok()?,
                    pixels,
                ));
            }
            let img = vga::parse(find(name)?).ok()?;
            Some(Bitmap::from_pixels(img.width, img.height, img.pixels))
        };
        let dac = if let Some(bytes) = find("palettes.json") {
            let rows: Vec<Vec<[u8; 3]>> = serde_json::from_slice(bytes).ok()?;
            rows.into_iter().next()?.try_into().ok()?
        } else {
            pal::PalFile::parse(find("1.PAL")?)
                .ok()?
                .vram_palette(0)
                .entries
        };
        Some(Self {
            pitch: load_vga("26.VGA")?,
            sprites: load_vga("27.VGA")?,
            goals: load_vga("29.VGA")?,
            dac,
        })
    }

    fn render_rgba(
        &self,
        scene: &Scene,
        f: usize,
        mirror: bool,
        kits: Option<[[u8; 3]; 12]>,
    ) -> Vec<u8> {
        let mut sc = scene.clone();
        tore::mirror_scene(&mut sc, mirror);
        let keepers = scene_kits::keeper_objects(&sc);
        let mut dac = self.dac;
        let mut sprites = self.sprites.clone();
        let mut keeper_sheet = None;
        if let Some(colours) = kits {
            for (k, c) in colours.iter().enumerate() {
                dac[KIT_COLOUR_FIRST + k] = c.map(|v| v >> 2);
            }
            let w = usize::from(sprites.width);
            let entry = scene_kits::outfit_entry;
            let mut ks = sprites.clone();
            scene_kits::recolour_sheet(&mut ks.pixels, w, [entry(2), entry(3)]);
            scene_kits::recolour_sheet(&mut sprites.pixels, w, [entry(0), entry(1)]);
            keeper_sheet = Some(ks);
        }
        let mut canvas = self.pitch.clone();
        let frame = &sc.frames[f.min(sc.frames.len().saturating_sub(1))];
        let fk = keepers.get(f).copied().unwrap_or_default();
        for (k, o) in frame.objects.iter().enumerate() {
            let id = o.sprite;
            if id > 999 {
                let (sx, dx, w) = if id == tore::LEFT_GOAL_ID {
                    (0, 0, 0x18)
                } else {
                    (0x18, 0x128, 0x17)
                };
                blit_transparent(&self.goals, sx, 0, &mut canvas, dx, 0x36, w, 0x14);
                continue;
            }
            let (ofs, w) = if id >= tore::BALL_FIRST_ID {
                (4, 4)
            } else {
                (0, 12)
            };
            let sheet = match &keeper_sheet {
                Some(s) if fk.contains(&Some(k)) => s,
                _ => &sprites,
            };
            blit_transparent(
                sheet,
                ((id % 24) * 12 + ofs) as i16,
                ((id / 24) * 11) as i16,
                &mut canvas,
                o.x as i16,
                i16::from(o.y) + tore::PITCH_TOP,
                w,
                11,
            );
        }
        let mut view = Bitmap::new(tore::VIEW_WIDTH, tore::VIEW_HEIGHT);
        blit_opaque(
            &canvas,
            i16::from(frame.camera_x),
            i16::from(frame.camera_y),
            &mut view,
            0,
            0,
            tore::VIEW_WIDTH as i16,
            tore::VIEW_HEIGHT as i16,
        );
        let mut rgba = Vec::with_capacity(usize::from(view.width) * usize::from(view.height) * 4);
        for &idx in &view.pixels {
            let [r, g, b] = dac[idx as usize];
            rgba.extend_from_slice(&[
                (r << 2) | (r >> 4),
                (g << 2) | (g >> 4),
                (b << 2) | (b >> 4),
                255,
            ]);
        }
        rgba
    }
}

pub struct SceneEditorState {
    analysis: analysis::Analysis,
    preview: preview::Preview,
    pub source_mode: usize, // 0 = assets/General/scenes.zip, 1 = Classic archive scenes/
    pub zip_path: PathBuf,
    pub original_zip: Vec<u8>,
    pub entries: BTreeMap<String, Vec<u8>>,
    pub scene_names: Vec<String>,
    pub scene_filter: usize, // 0 = All, 1 = Goals, 2 = Chances
    pub search: String,
    pub selected_scene: usize,
    pub current: Option<Scene>,
    pub frame_idx: usize,
    pub sub_phase: f32,
    pub selected_obj: usize,
    pub playing: bool,
    pub speed_idx: usize, // 0.25, 0.5, 1.0, 2.0
    pub smooth: bool,
    pub mirror: bool,
    pub debug_overlay: bool,
    pub dirty: bool,
    pub view_layout: usize, // 0 = Pixel-HD, 1 = Classic + Pixel-HD, 2 = Classic
    pub venue_size: usize,
    pub venue_cond: usize,
    pub comp_idx: usize,
    pub weather_idx: usize,
    pub floodlights: bool,
    pub home_kit: usize,
    pub away_kit: usize,
    pub clipboard: Option<Frame>,
    pub last_tick: f64,
    pub loaded_root: PathBuf,
    // Render caches
    classic_stage: Option<ClassicStage>,
    playback: Option<Playback>,
    playback_sig: u64,
    pixel_tex: Option<egui::TextureHandle>,
    classic_tex: Option<egui::TextureHandle>,
    rendered_frame_sig: u64,
}

impl Default for SceneEditorState {
    fn default() -> Self {
        Self {
            analysis: Default::default(),
            preview: Default::default(),
            source_mode: 0,
            zip_path: PathBuf::new(),
            original_zip: Vec::new(),
            entries: BTreeMap::new(),
            scene_names: Vec::new(),
            scene_filter: 0,
            search: String::new(),
            selected_scene: 0,
            current: None,
            frame_idx: 0,
            sub_phase: 0.0,
            selected_obj: 0,
            playing: false,
            speed_idx: 2, // 1.0x
            smooth: true,
            mirror: false,
            debug_overlay: false,
            dirty: false,
            view_layout: 0,
            venue_size: 2,
            venue_cond: 2,
            comp_idx: 0,
            weather_idx: 0,
            floodlights: false,
            home_kit: 0,
            away_kit: 1,
            clipboard: None,
            last_tick: 0.0,
            loaded_root: PathBuf::new(),
            classic_stage: None,
            playback: None,
            playback_sig: 0,
            pixel_tex: None,
            classic_tex: None,
            rendered_frame_sig: 0,
        }
    }
}

const SPEEDS: [f32; 4] = [0.25, 0.5, 1.0, 2.0];

impl SceneEditorState {
    pub fn load_for_root(&mut self, game_root: &Path) -> Result<()> {
        let classic_zip = active_classic_archive(game_root);
        self.classic_stage = classic_zip
            .as_deref()
            .and_then(ClassicStage::from_classic_zip);

        let target = if self.source_mode == 1 {
            classic_zip.unwrap_or_default()
        } else {
            game_root.join("assets/General/scenes.zip")
        };
        if !target.is_file() {
            self.zip_path.clear();
            self.classic_tex = None;
            self.scene_names.clear();
            self.current = None;
            self.loaded_root = game_root.to_owned();
            return Ok(());
        }
        let raw = fs::read(&target)?;
        let entries = read_zip_entries(&raw)?;
        let mut names: Vec<String> = entries
            .keys()
            .filter(|k| {
                let f = k.rsplit('/').next().unwrap_or(k);
                f.contains('.')
                    && matches!(
                        f.rsplit('.')
                            .next()
                            .unwrap_or("")
                            .to_ascii_uppercase()
                            .as_str(),
                        "T" | "V" | "TE" | "VE" | "TJ" | "VJ"
                    )
            })
            .cloned()
            .collect();
        names.sort_by_key(|n| {
            let (id, kind) = n.rsplit('/').next().unwrap().rsplit_once('.').unwrap();
            (
                kind.to_ascii_uppercase(),
                id.parse::<u32>().unwrap_or(u32::MAX),
            )
        });
        self.analysis.pool = analysis::Pool::read(&names, &entries);
        self.classic_tex = None;
        self.zip_path = target;
        self.original_zip = raw;
        self.entries = entries;
        self.scene_names = names;
        self.selected_scene = 0;
        self.dirty = false;
        self.loaded_root = game_root.to_owned();
        self.open_selected()?;
        Ok(())
    }

    fn open_selected(&mut self) -> Result<()> {
        self.playing = false;
        self.frame_idx = 0;
        self.sub_phase = 0.0;
        self.selected_obj = 0;
        self.playback = None;
        self.playback_sig = 0;
        self.rendered_frame_sig = 0;
        if let Some(name) = self.scene_names.get(self.selected_scene) {
            if let Some(raw) = self.entries.get(name) {
                self.current = tore::parse_scene(raw).ok().filter(|s| !s.frames.is_empty());
                return Ok(());
            }
        }
        self.current = None;
        Ok(())
    }

    pub fn stage_current(&mut self) -> Result<()> {
        if let (Some(name), Some(scene)) = (
            self.scene_names.get(self.selected_scene).cloned(),
            &self.current,
        ) {
            ensure!(scene.frames.len() <= 127, "Maximal 127 Bilder pro Szene");
            let bytes = scene.to_bytes();
            let _ = tore::parse_scene(&bytes)?;
            if self.entries.get(&name) == Some(&bytes) {
                return Ok(());
            }
            self.entries.insert(name, bytes);
            self.analysis.pool = analysis::Pool::read(&self.scene_names, &self.entries);
            self.dirty = true;
            self.playback = None;
            self.playback_sig = 0;
            self.rendered_frame_sig = 0;
        }
        Ok(())
    }

    pub fn save_archive(&mut self) -> Result<()> {
        ensure!(
            !self.zip_path.as_os_str().is_empty(),
            "Kein Szenenarchiv geladen"
        );
        let updated = save_zip_file_checked(&self.zip_path, &self.original_zip, &self.entries)?;
        self.original_zip = updated;
        self.dirty = false;
        Ok(())
    }

    fn is_goal_scene(&self) -> bool {
        self.scene_names
            .get(self.selected_scene)
            .map(|n| {
                let ext = n.rsplit('.').next().unwrap_or("").to_ascii_uppercase();
                ext.starts_with('T')
            })
            .unwrap_or(true)
    }

    fn build_venue(&self) -> Venue {
        let mut v = Venue::default();
        v.size = self.venue_size.min(3);
        v.condition = self.venue_cond.min(2);
        v.competition = match self.comp_idx {
            1 => Competition::Dfb,
            2 => Competition::Champions,
            3 => Competition::Europa,
            4 => Competition::Conference,
            _ => Competition::Liga,
        };
        v.weather = Weather::ALL[self.weather_idx.min(4)];
        v.lights = Some(self.floodlights || v.competition.night());
        self.preview.venue(&mut v, self.home_kit);
        v
    }

    fn follow(&mut self, old: usize) {
        let Some(pb) = &self.playback else { return };
        let tracks = pb.tracks();
        let Some(id) = tracks.get(old).and_then(|row| row[self.selected_obj]) else {
            if let Some(sc) = &self.current {
                if sc
                    .frames
                    .get(old)
                    .is_some_and(|f| matches!(f.objects[self.selected_obj].sprite, 142..=144))
                {
                    if let Some(i) = sc.frames[self.frame_idx]
                        .objects
                        .iter()
                        .position(|o| matches!(o.sprite, 142..=144))
                    {
                        self.selected_obj = i;
                    }
                }
            }
            return;
        };
        if let Some(i) = tracks[self.frame_idx].iter().position(|k| *k == Some(id)) {
            self.selected_obj = i;
        }
    }

    fn ensure_rendered(&mut self, ctx: &egui::Context) {
        use std::hash::{Hash, Hasher};
        let Some(scene) = &self.current else { return };
        let goal = self.is_goal_scene();
        let kits = self.preview.colours(self.home_kit, self.away_kit);
        let venue = self.build_venue();
        let mut hash = std::hash::DefaultHasher::new();
        (format!("{venue:?}"), kits, self.mirror, goal).hash(&mut hash);
        let pb_sig = hash.finish();
        if self.playback.is_none() || self.playback_sig != pb_sig {
            self.analysis.stills.clear();
            let mut sc = scene.clone();
            tore::mirror_scene(&mut sc, self.mirror);
            let keepers = scene_kits::keeper_objects(&sc);

            self.playback = Some(Playback::new(venue, &sc, goal, kits, &keepers));
            self.playback_sig = pb_sig;
            self.rendered_frame_sig = 0;
        }

        let phase_q = if self.smooth {
            (self.sub_phase * 20.0).round() as u64
        } else {
            0
        };
        let frame_sig = (((self.analysis.ghosts && !self.playing) as u64) << 60)
            ^ pb_sig
            ^ ((self.frame_idx as u64) << 48)
            ^ (phase_q << 15)
            ^ (self.smooth as u64);
        if self.rendered_frame_sig == frame_sig && self.pixel_tex.is_some() {
            return;
        }
        self.rendered_frame_sig = frame_sig;

        self.preview.ghosts.clear();
        if self.analysis.ghosts && !self.playing {
            if let Some(pb) = &self.playback {
                for i in [self.frame_idx.wrapping_sub(1), self.frame_idx + 1] {
                    if i < scene.frames.len() {
                        let img = pb.ghost(i, self.frame_idx);
                        self.preview.ghosts.push(ctx.load_texture(
                            "ghost",
                            egui::ColorImage::from_rgba_premultiplied([728, 384], img.data()),
                            egui::TextureOptions::NEAREST,
                        ));
                    }
                }
            }
        }
        // Render real Pixel-HD 2.0 frame (728x384)
        if let Some(pb) = &mut self.playback {
            let n = self.frame_idx.min(scene.frames.len() - 1);
            pb.set_frame(n, 0, 100);
            let now = if self.smooth {
                (self.sub_phase * 100.0) as f64
            } else {
                0.0
            };
            if let Some(pix) = pb.update(now, self.smooth) {
                let img = egui::ColorImage::from_rgba_unmultiplied(
                    [pix.width() as usize, pix.height() as usize],
                    pix.data(),
                );
                self.pixel_tex =
                    Some(ctx.load_texture("scene_pixel_hd", img, egui::TextureOptions::NEAREST));
            }
        }

        // Render real Classic 182x96 frame if Classic VGA assets exist
        if let Some(stage) = &self.classic_stage {
            let rgba = stage.render_rgba(scene, self.frame_idx, self.mirror, kits);
            let img = egui::ColorImage::from_rgba_unmultiplied(
                [tore::VIEW_WIDTH as usize, tore::VIEW_HEIGHT as usize],
                &rgba,
            );
            self.classic_tex =
                Some(ctx.load_texture("scene_classic_vga", img, egui::TextureOptions::NEAREST));
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        game_root: &Path,
        pkg: Option<&Package>,
    ) -> Result<Option<String>> {
        if self.loaded_root != game_root && !self.dirty {
            self.load_for_root(game_root)?;
        }
        let mut status = None;

        // Top Control Bar (Spielszenen-Debug style!)
        theme::card_frame().show(ui, |ui| -> Result<()> {
            ui.horizontal_wrapped(|ui| -> Result<()> {
                let prev = self.source_mode;
                if theme::nav_tab(ui, self.source_mode == 0, "scenes.zip").clicked() {
                    self.source_mode = 0;
                }
                if theme::nav_tab(
                    ui,
                    self.source_mode == 1,
                    lang.t("Classic-Szenen|Classic scenes|Scene Classic"),
                )
                .clicked()
                {
                    self.source_mode = 1;
                }
                if self.source_mode != prev {
                    if self.dirty{
                        self.source_mode=prev;
                        status=Some(lang.t("Bitte zuerst speichern.|Please save first.|Salva prima.").into());
                    }else if let Err(e)=self.load_for_root(game_root){self.source_mode=prev;return Err(e)}
                }

                ui.separator();
                for (idx, lbl) in [
                    (0, "Pixel-HD 2.0"),
                    (1, "Classic + Pixel-HD"),
                    (2, "Classic"),
                ] {
                    if theme::nav_tab(ui, self.view_layout == idx, lbl).clicked() {
                        self.view_layout = idx;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| -> Result<()> {
                    if ui
                        .add_enabled(
                            self.dirty,
                            theme::primary_button(lang.t(
                                "Szenenarchiv speichern|Save scenes archive|Salva archivio",
                            )),
                        )
                        .clicked()
                    {
                        self.save_archive()?;
                        status = Some(
                            lang.t("scenes.zip gespeichert (+ .bak)|scenes.zip saved (+ .bak)|scenes.zip salvato")
                                .into(),
                        );
                    }
                    Ok(())
                })
                .inner?;
                Ok(())
            })
            .inner
        })
        .inner?;

        ui.add_space(6.0);

        if self.scene_names.is_empty() {
            theme::card_frame().show(ui, |ui| {
                ui.label(lang.t(
                    "Keine Szenen in dieser Quelle gefunden.|No scenes found in this source.|Nessuna scena trovata.",
                ));
            });
            return Ok(status);
        }

        let previous = (self.selected_scene, self.frame_idx);
        // Smooth Playback Ticker (18.2 Hz / 2 ticks = 9.1 FPS base, scaled by speed)
        if self.playing {
            let now = ui.ctx().input(|i| i.time);
            let dt = if self.last_tick > 0.0 {
                (now - self.last_tick).clamp(0.0, 0.1) as f32
            } else {
                0.0
            };
            self.last_tick = now;
            let base_fps = 9.1 * SPEEDS[self.speed_idx.min(3)];
            self.sub_phase += dt * base_fps;
            if self.sub_phase >= 1.0 {
                let steps = self.sub_phase.floor() as usize;
                self.sub_phase -= steps as f32;
                if let Some(sc) = &self.current {
                    if !sc.frames.is_empty() {
                        self.frame_idx = (self.frame_idx + steps) % sc.frames.len();
                    }
                }
            }
            ui.ctx().request_repaint();
        } else {
            self.last_tick = 0.0;
        }

        if self.preview.sync(pkg) {
            self.playback = None;
        }
        ui.horizontal_top(|ui| -> Result<()> {
            // Left Sidebar: Filterable Scene List (explicitly vertical!)
            ui.vertical(|ui| -> Result<()> {
                ui.set_width(210.0);
                theme::card_frame().show(ui, |ui| -> Result<()> {
                    ui.vertical(|ui| -> Result<()> {
                        ui.set_width(188.0);
                        ui.horizontal(|ui| {
                            for (fi, lbl) in [
                                (0, lang.t("Alle|All|Tutte")),
                                (1, lang.t("Tore|Goals|Gol")),
                                (2, lang.t("Chancen|Miss|Occas.")),
                            ] {
                                if theme::nav_tab(ui, self.scene_filter == fi, lbl).clicked() {
                                    self.scene_filter = fi;
                                }
                            }
                        });
                        ui.add(
                            egui::TextEdit::singleline(&mut self.search)
                                .desired_width(182.0)
                                .hint_text("Szene suchen ..."),
                        );
                        self.analysis.pool.ui(ui,lang);
                        ui.add_space(4.0);
                        let q = self.search.to_uppercase();
                        egui::ScrollArea::vertical()
                            .id_salt("scenes_list")
                            .max_height(ui.available_height().max(80.))
                            .show(ui, |ui| -> Result<()> {
                                for i in 0..self.scene_names.len() {
                                    let label = self.scene_names[i].clone();
                                    let short = label.rsplit('/').next().unwrap_or(&label);
                                    let ext = short.rsplit('.').next().unwrap_or("").to_ascii_uppercase();
                                    let is_goal = ext.starts_with('T');
                                    if self.scene_filter == 1 && !is_goal {
                                        continue;
                                    }
                                    if self.scene_filter == 2 && is_goal {
                                        continue;
                                    }
                                    if !q.is_empty() && !short.to_uppercase().contains(&q) {
                                        continue;
                                    }
                                    let sel = self.selected_scene == i;
                                    ui.horizontal(|ui| -> Result<()> {
                                        ui.label(
                                            RichText::new(if is_goal { "TOR" } else { "CHN" })
                                                .size(10.5)
                                                .strong()
                                                .color(if is_goal { theme::HD_GREEN } else { theme::HD_GOLD }),
                                        );
                                        if ui.selectable_label(sel, short).clicked() {
                                            self.selected_scene = i;
                                            self.open_selected()?;
                                        }
                                        Ok(())
                                    })
                                    .inner?;
                                }
                                Ok(())
                            })
                            .inner?;
                        Ok(())
                    })
                    .inner
                })
                .inner
            })
            .inner?;

            ui.add_space(6.0);

            // Right Main Stage: ONE unified clean full-width HD royal-navy panel!
            let right_w = (ui.available_width() - 4.0).max(520.0);
            let avail_h = (ui.available_height() - 4.0).max(460.0);
            egui::ScrollArea::vertical().id_salt("sc_work").max_height(avail_h).show(ui,|ui| -> Result<()> {
                ui.set_width(right_w-12.);
                let mut changed = false;let mut transport=None;

                theme::card_frame().show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width((right_w - 40.0).max(440.0));
                        ui.set_min_height(avail_h - 24.0);

                        // Match Context Strip (inline inside panel — no extra box!)
                        ui.horizontal_wrapped(|ui| {
                            egui::ComboBox::from_id_salt("sc_comp")
                                .width(120.0)
                                .selected_text(["Liga", "DFB-Pokal", "Champions L.", "Europa L.", "Conference L."][self.comp_idx.min(4)])
                                .show_ui(ui, |ui| {
                                    for (ci, lbl) in ["Liga", "DFB-Pokal", "Champions L.", "Europa L.", "Conference L."].iter().enumerate() {
                                        ui.selectable_value(&mut self.comp_idx, ci, *lbl);
                                    }
                                });
                            egui::ComboBox::from_id_salt("sc_weather")
                                .width(88.0)
                                .selected_text(["Klar", "Bewölkt", "Regen", "Schnee", "Nebel"][self.weather_idx.min(4)])
                                .show_ui(ui, |ui| {
                                    for (wi, lbl) in ["Klar", "Bewölkt", "Regen", "Schnee", "Nebel"].iter().enumerate() {
                                        ui.selectable_value(&mut self.weather_idx, wi, *lbl);
                                    }
                                });
                            egui::ComboBox::from_id_salt("sc_size")
                                .width(78.0)
                                .selected_text(["Klein", "Mittel", "Groß", "Arena"][self.venue_size.min(3)])
                                .show_ui(ui, |ui| {
                                    for (si, lbl) in ["Klein", "Mittel", "Groß", "Arena"].iter().enumerate() {
                                        ui.selectable_value(&mut self.venue_size, si, *lbl);
                                    }
                                });
                            egui::ComboBox::from_id_salt("sc_cond")
                                .width(76.0)
                                .selected_text(["Alt", "Normal", "Top"][self.venue_cond.min(2)])
                                .show_ui(ui, |ui| {
                                    for (ci, lbl) in ["Alt", "Normal", "Top"].iter().enumerate() {
                                        ui.selectable_value(&mut self.venue_cond, ci, *lbl);
                                    }
                                });
                            ui.checkbox(&mut self.floodlights, "Flutlicht");
                            ui.checkbox(&mut self.smooth, "Zwischenbilder");
                            ui.checkbox(&mut self.mirror, "Spiegeln");
                            ui.checkbox(&mut self.debug_overlay, "Edit-Overlay");
                        });
                        self.preview.controls(ui,lang,&mut self.home_kit,&mut self.away_kit,self.comp_idx!=0);
                        if !self.playing{self.sub_phase=0.;}
                        self.preview.pack.clone().render(||self.ensure_rendered(ui.ctx()));
                        if self.current.is_none(){ui.colored_label(theme::HD_GOLD,lang.t("Leere oder ungültige Szene|Empty or invalid scene|Scena vuota o non valida"));return}
                        self.timeline(ui,lang);
                        if previous.0==self.selected_scene && previous.1!=self.frame_idx {
                            self.follow(previous.1);
                            self.preview.pack.clone().render(||self.ensure_rendered(ui.ctx()));
                        }
                        let inspected=self.frame_idx;
                        theme::rule(ui);
                        // Real Preview Viewport
                        if let Some(scene) = &mut self.current {
                            let count = scene.frames.len().max(1);
                            self.frame_idx = self.frame_idx.min(count - 1);
                            let cur_scene_name = self
                                .scene_names
                                .get(self.selected_scene)
                                .cloned()
                                .unwrap_or_default();

                            ui.horizontal(|ui| {
                                theme::section_heading(
                                    ui,
                                    &format!("Szene {}", cur_scene_name.rsplit('/').next().unwrap_or(&cur_scene_name)),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "·  Bild {:02} / {:02}  ·  Pixel-HD 728×384",
                                        self.frame_idx + 1,
                                        count
                                    ))
                                    .color(theme::HD_MUTED),
                                );
                            });
                            ui.add_space(4.0);

                            let overlay=analysis::Overlay{scene,index:self.frame_idx,tracks:self.playback.as_ref().unwrap().tracks(),mirror:self.mirror,options:&self.analysis,ghosts:&self.preview.ghosts};
                            let mut frame=scene.frames[self.frame_idx].clone();
                            let pane_w=(if self.view_layout==1{(ui.available_width()-ui.spacing().item_spacing.x)/2.}else{ui.available_width()}).min((avail_h*0.84).clamp(355.,900.));
                            let mirror = self.mirror;
                            let debug = self.debug_overlay;
                            let sel = &mut self.selected_obj;

                            ui.horizontal(|ui| {
                                if self.view_layout == 1 || self.view_layout == 2 {
                                    let cw = pane_w;
                                    let ch = cw * (96.0 / 182.0);
                                    draw_preview_pane(
                                        ui,
                                        "Classic (182×96)",
                                        self.classic_tex.as_ref(),
                                        vec2(cw, ch),
                                        &mut frame, &overlay, false, !self.playing,
                                        mirror,
                                        debug,
                                        sel,
                                        self.view_layout == 2,
                                        &mut changed,
                                    );
                                }
                                if self.view_layout == 0 || self.view_layout == 1 {
                                    let pw = pane_w;
                                    let ph = pw * (384.0 / 728.0);
                                    draw_preview_pane(
                                        ui,
                                        "Pixel-HD 2.0 (728×384)",
                                        self.pixel_tex.as_ref(),
                                        vec2(pw, ph),
                                        &mut frame, &overlay, true, !self.playing,
                                        mirror,
                                        debug,
                                        sel,
                                        true,
                                        &mut changed,
                                    );
                                }
                            });

                            if changed{scene.frames[self.frame_idx]=frame;}
                            ui.add_space(6.0);
                            theme::rule(ui);
                            ui.add_space(2.0);

                            // Transport Bar
                            ui.horizontal_wrapped(|ui| {
                                if ui.button("|<").clicked() {
                                    self.frame_idx = 0;
                                    self.sub_phase = 0.0;
                                }
                                if ui.button("<").clicked() {
                                    self.playing = false;
                                    self.frame_idx = self.frame_idx.saturating_sub(1);
                                    self.sub_phase = 0.0;
                                }
                                let play_btn = if self.playing { "Pause" } else { "Play" };
                                if ui.add(theme::primary_button(play_btn)).clicked() {
                                    self.playing = !self.playing;ui.ctx().request_repaint();
                                }
                                if ui.button(">").clicked() {
                                    self.playing = false;
                                    self.frame_idx = (self.frame_idx + 1).min(count - 1);
                                    self.sub_phase = 0.0;
                                }
                                let prev_f = self.frame_idx;
                                ui.add(
                                    egui::Slider::new(&mut self.frame_idx, 0..=count - 1)
                                        .text(lang.t("Bild|Frame|Frame")),
                                );
                                if self.frame_idx != prev_f {self.playing=false;
                                    self.sub_phase = 0.0;
                                }
                                ui.separator();
                                for (si, sp) in ["0.25x", "0.5x", "1x", "2x"].iter().enumerate() {
                                    if theme::nav_tab(ui, self.speed_idx == si, sp).clicked() {
                                        self.speed_idx = si;
                                    }
                                }
                            });

                            ui.add_space(4.0);

                            if inspected!=self.frame_idx{transport=Some(inspected);ui.ctx().request_repaint();}
                            // Frame manipulation & Selected Object Inspector
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(lang.t("Bild kopieren|Copy frame|Copia frame")).clicked() {
                                    self.clipboard = Some(scene.frames[self.frame_idx].clone());
                                }
                                if ui.button(lang.t("+ Einfügen|+ Insert|+ Inserisci")).clicked()
                                    && scene.frames.len() < 127
                                {
                                    let f = self
                                        .clipboard
                                        .clone()
                                        .unwrap_or_else(|| scene.frames[self.frame_idx].clone());
                                    analysis::shift_sounds(scene,self.frame_idx+1,true);scene.frames.insert(self.frame_idx + 1, f);
                                    scene.last_frame = (scene.frames.len() - 1) as u8;
                                    self.frame_idx += 1;
                                    changed = true;
                                }
                                if ui.button(lang.t("- Entfernen|- Delete|- Elimina")).clicked()
                                    && scene.frames.len() > 1
                                {
                                    analysis::shift_sounds(scene,self.frame_idx,false);scene.frames.remove(self.frame_idx);
                                    scene.last_frame = (scene.frames.len() - 1) as u8;
                                    self.frame_idx = self.frame_idx.min(scene.frames.len() - 1);
                                    changed = true;
                                }

                                ui.separator();
                                let frame = &mut scene.frames[self.frame_idx];
                                ui.label(RichText::new("Obj:").color(theme::HD_SKY));
                                ui.add(egui::DragValue::new(&mut self.selected_obj).range(0..=26));
                                let idx = self.selected_obj.min(frame.objects.len().saturating_sub(1));
                                if let Some(obj) = frame.objects.get_mut(idx) {
                                    ui.label("X");
                                    if ui.add(egui::DragValue::new(&mut obj.x).clamp_existing_to_range(false).range(0..=if obj.sprite>=142{316}else{308})).changed() {
                                        changed = true;
                                    }
                                    ui.label("Y");
                                    if ui.add(egui::DragValue::new(&mut obj.y).clamp_existing_to_range(false).range(0..=76)).changed() {
                                        changed = true;
                                    }
                                    ui.label("Sprite");
                                    if ui.add(egui::DragValue::new(&mut obj.sprite).clamp_existing_to_range(false).range(0..=1024)).changed() {
                                        changed = true;
                                    }
                                    ui.label("CamX");
                                    if ui.add(egui::DragValue::new(&mut frame.camera_x).clamp_existing_to_range(false).range(0..=138)).changed() {
                                        changed = true;
                                    }
                                    ui.label("CamY");
                                    if ui.add(egui::DragValue::new(&mut frame.camera_y).clamp_existing_to_range(false).range(0..=32)).changed() {
                                        changed = true;
                                    }
                                }
                            });
                        }
                    });
                });

                if let Some(old)=transport{if !changed{self.follow(old);}}
                if changed {
                    self.playing=false;ui.ctx().request_repaint();self.stage_current()?;
                }
                Ok(())
            })
            .inner?;
            Ok(())
        })
        .inner?;

        Ok(status)
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_preview_pane(
    ui: &mut Ui,
    title: &str,
    tex: Option<&egui::TextureHandle>,
    size: egui::Vec2,
    frame: &mut Frame,
    overlay: &analysis::Overlay,
    hd: bool,
    paused: bool,
    mirror: bool,
    debug_overlay: bool,
    selected: &mut usize,
    interactive: bool,
    changed: &mut bool,
) {
    ui.vertical(|ui| {
        ui.label(RichText::new(title).size(11.5).color(theme::TEXT_MUTED));
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let p = ui.painter_at(rect);

        if let Some(t) = tex {
            p.image(
                t.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            p.rect_filled(rect, CornerRadius::same(6), theme::BG_INPUT);
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Keine Classic-VGA-Assets geladen",
                egui::FontId::proportional(13.0),
                theme::TEXT_MUTED,
            );
        }
        p.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.5, theme::BORDER_ACCENT),
            egui::StrokeKind::Inside,
        );

        if !paused || tex.is_none() {
            return;
        }
        let cam = analysis::camera(frame, mirror, hd);
        let scale = rect.width() / 182.;
        let to_screen = |o: &tore::SceneObject| {
            rect.min + (analysis::center(o, mirror) - cam).to_vec2() * scale
        };
        let drag_id = resp.id.with("actor");
        if interactive && (resp.clicked() || resp.drag_started()) {
            let pos = ui
                .input(|i| i.pointer.press_origin())
                .or(resp.interact_pointer_pos());
            let hit = pos.and_then(|pt| {
                frame
                    .objects
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.sprite < 145)
                    .map(|(i, o)| (i, to_screen(o).distance(pt)))
                    .filter(|(_, d)| *d < 18.)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
            });
            ui.data_mut(|d| d.remove::<usize>(drag_id));
            if let Some((i, _)) = hit {
                *selected = i;
                ui.data_mut(|d| d.insert_temp(drag_id, i));
                ui.ctx().request_repaint();
            }
        }
        if interactive && debug_overlay && resp.dragged() {
            if let (Some(i), Some(pt)) = (
                ui.data(|d| d.get_temp::<usize>(drag_id)),
                resp.interact_pointer_pos(),
            ) {
                let o = &mut frame.objects[i];
                let delta = (pt - to_screen(o)) / scale;
                o.x = (o.x as f32 + if mirror { -delta.x } else { delta.x })
                    .round()
                    .clamp(0., if o.sprite >= 142 { 316. } else { 308. })
                    as u16;
                o.y = (o.y as f32 + delta.y).round().clamp(0., 76.) as u8;
                *changed = true;
            }
        }
        overlay.draw(&p, rect, *selected, hd);
        if debug_overlay {
            for (i, obj) in frame.objects.iter().enumerate() {
                if obj.sprite >= 145 {
                    continue;
                }
                let pt = to_screen(obj);
                if !rect.contains(pt) {
                    continue;
                }
                let is_sel = i == *selected;
                let col = if is_sel {
                    theme::ACCENT_GOLD
                } else if obj.sprite >= tore::BALL_FIRST_ID {
                    Color32::WHITE
                } else {
                    theme::ACCENT_EMERALD
                };
                p.circle_stroke(pt, if is_sel { 9.0 } else { 5.5 }, Stroke::new(1.5, col));
                p.text(
                    pos2(pt.x + 7.0, pt.y - 10.0),
                    egui::Align2::LEFT_TOP,
                    format!("#{i} ({})", obj.sprite),
                    egui::FontId::monospace(10.0),
                    theme::ACCENT_GOLD,
                );
            }
        }
    });
}
