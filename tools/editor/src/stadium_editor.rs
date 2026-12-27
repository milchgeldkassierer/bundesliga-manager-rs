//! BMP 2.0 Stadium Editor (`Stadien.zip` Format 2) with live Pixel-HD preview
//! and direct HD/Classic stadium image import/export.

use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Color32, Ui, vec2};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

use crate::{
    assets_io::{
        active_classic_archive, decode_image, decode_indexed_png_palette,
        encode_classic_indexed_png, encode_png, encode_webp, read_zip_entries,
        replace_atlas_tile, update_classic_archive_entry, write_hd_asset_and_manifest,
        write_zip_bytes,
    },
    dialogs::{DialogKind, DialogManager, DialogResult},
    i18n::Lang,
    packages::{Package, valid_hex_rgb},
};

fn take_dialog(completed: &mut Option<DialogResult>, want_tag: &str) -> Option<std::path::PathBuf> {
    let matches = match completed.as_ref().map(|r| &r.kind) {
        Some(DialogKind::PickFile { tag, .. }) | Some(DialogKind::SaveFile { tag }) => tag == want_tag,
        _ => false,
    };
    if matches {
        completed.take().map(|r| r.path)
    } else {
        None
    }
}

pub const ARCHITECTURES: [&str; 10] = [
    "stand", "wall", "diamond", "brick", "track", "forest", "silver", "wembley", "sevilla",
    "prague",
];
pub const ROOFS: [&str; 14] = [
    "wave", "membrane", "ring", "flat", "truss", "saw", "concrete", "solar", "pylon", "timber",
    "arch", "sliding", "cable", "fold",
];
pub const FRONTS: [&str; 9] = [
    "track", "octagon", "rail", "glass", "fence", "stone", "stripe", "mosaic", "mesh",
];
pub const HORIZONS: [&str; 6] = ["city", "forest", "ridge", "closed", "park", "industry"];
pub const FINALS: [&str; 4] = ["dfb", "champions", "europa", "conference"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StadiumInfo {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub clubs: Vec<ClubVenueMap>,
    #[serde(default)]
    pub finals: Vec<FinalVenueMap>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClubVenueMap {
    pub club_id: u16,
    pub venue_id: String,
    pub reference_capacity: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unlock_capacity: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FinalVenueMap {
    pub competition: String,
    pub venue_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StandConfig {
    pub roof: String,
    pub front: String,
    pub horizon: String,
    pub eave: u16,
    pub span: u16,
    pub posts: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VenueLayer {
    pub kind: String, // "rect" | "line"
    pub x: u16,
    pub y: u16,
    pub x2: u16,
    pub y2: u16,
    pub color: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VenueProfile {
    pub name: String,
    pub architecture: String,
    pub seat: String,
    pub accent: String,
    pub steel: String,
    pub turf: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stand: Option<StandConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<VenueLayer>,
}

#[derive(Clone)]
pub struct StadiumArchive {
    pub info: StadiumInfo,
    pub venues: BTreeMap<String, VenueProfile>,
    pub extra_entries: BTreeMap<String, Vec<u8>>,
}

impl StadiumArchive {
    pub fn empty() -> Self {
        Self {
            info: StadiumInfo {
                format: "bmp-stadiums".into(),
                version: 2,
                clubs: Vec::new(),
                finals: Vec::new(),
            },
            venues: BTreeMap::new(),
            extra_entries: BTreeMap::new(),
        }
    }

    pub fn from_package(pkg: &Package) -> Result<Option<Self>> {
        let Some(key) = pkg.manifest["stadiums"].as_str() else {
            return Ok(None);
        };
        let Some(raw) = pkg.entries.get(key) else {
            return Ok(None);
        };
        let entries = read_zip_entries(raw)?;
        let info_raw = entries.get("info.json").context("Stadien.zip: info.json fehlt")?;
        let info: StadiumInfo = serde_json::from_slice(info_raw)?;
        ensure!(
            info.format == "bmp-stadiums" && matches!(info.version, 1 | 2),
            "Ungültiges Stadionformat"
        );
        let mut venues = BTreeMap::new();
        let mut extra_entries = BTreeMap::new();
        for (k, v) in entries {
            if k == "info.json" {
                continue;
            }
            if let Some(stem) = k.strip_prefix("venues/").and_then(|s| s.strip_suffix(".json")) {
                let prof: VenueProfile = serde_json::from_slice(&v)
                    .with_context(|| format!("Ungültiges Stadionprofil: {k}"))?;
                venues.insert(stem.to_owned(), prof);
            } else {
                extra_entries.insert(k, v);
            }
        }
        Ok(Some(Self {
            info,
            venues,
            extra_entries,
        }))
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(self.info.format == "bmp-stadiums", "format muss bmp-stadiums sein");
        for c in &self.info.clubs {
            ensure!(c.club_id < 200, "Ungültige club_id: {}", c.club_id);
            ensure!(
                self.venues.contains_key(&c.venue_id),
                "Referenziertes Profil fehlt: {}",
                c.venue_id
            );
            ensure!(c.reference_capacity > 0, "reference_capacity muss > 0 sein");
        }
        for f in &self.info.finals {
            ensure!(FINALS.contains(&f.competition.as_str()), "Ungültiges Finale: {}", f.competition);
            ensure!(
                self.venues.contains_key(&f.venue_id),
                "Final-Profil fehlt: {}",
                f.venue_id
            );
        }
        for (id, v) in &self.venues {
            ensure!(
                !id.is_empty()
                    && id.len() <= 48
                    && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
                "Ungültige venue_id: {id}"
            );
            ensure!(!v.name.trim().is_empty() && v.name.chars().count() <= 40, "Ungültiger Stadionname");
            ensure!(ARCHITECTURES.contains(&v.architecture.as_str()), "Unbekannte Architektur: {}", v.architecture);
            ensure!(valid_hex_rgb(&v.seat) && valid_hex_rgb(&v.accent) && valid_hex_rgb(&v.steel), "Ungültige Hex-Farbe in {id}");
            ensure!(v.turf <= 3, "turf muss 0..=3 sein");
            ensure!(v.layers.len() <= 128, "Maximal 128 Layer erlaubt");
            for l in &v.layers {
                ensure!(l.x <= 1279 && l.x2 <= 1279 && l.y <= 141 && l.y2 <= 141, "Layer außerhalb 1280x142");
                ensure!(valid_hex_rgb(&l.color), "Ungültige Layer-Farbe");
            }
        }
        Ok(())
    }

    pub fn write_to_package(&mut self, pkg: &mut Package) -> Result<()> {
        self.info.version = 2;
        self.validate()?;
        let mut entries = self.extra_entries.clone();
        entries.insert("info.json".into(), serde_json::to_vec_pretty(&self.info)?);
        for (id, prof) in &self.venues {
            entries.insert(format!("venues/{id}.json"), serde_json::to_vec_pretty(prof)?);
        }
        let zip_bytes = write_zip_bytes(&entries)?;
        pkg.entries.insert("Stadien.zip".into(), zip_bytes);
        pkg.manifest["stadiums"] = serde_json::json!("Stadien.zip");
        pkg.sync_manifest_entry()?;
        pkg.dirty = true;
        Ok(())
    }

    pub fn is_venue_shared(&self, venue_id: &str) -> bool {
        let club_uses = self.info.clubs.iter().filter(|c| c.venue_id == venue_id).count();
        let final_uses = self.info.finals.iter().filter(|f| f.venue_id == venue_id).count();
        club_uses + final_uses > 1
    }
}

#[derive(Default)]
pub struct StadiumEditorState {
    pub archive: Option<StadiumArchive>,
    pub loaded_pkg_id: String,
    pub selected_mode: usize, // 0 = Clubs, 1 = Finals, 2 = Stand Images (HD/Classic)
    pub selected_idx: usize,
    pub preview_occupancy: f32,
    pub preview_floodlight: bool,
    pub preview_weather: usize, // 0 clear, 1 rain, 2 snow
    pub preview_pitch_quality: u8, // 1..=6
    pub img_tier: usize, // stands-0..3
    pub img_state: usize, // 0..2
}

fn parse_rgb(hex: &str) -> [u8; 3] {
    if hex.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        ) {
            return [r, g, b];
        }
    }
    [120, 130, 145]
}

fn hex_edit(ui: &mut Ui, label: &str, hex: &mut String) -> bool {
    let mut rgb = parse_rgb(hex);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            *hex = format!("{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
            changed = true;
        }
        ui.monospace(hex.as_str());
    });
    changed
}

/// Renders a live Pixel-HD-style stadium & turf preview (`640x180`) directly from a `VenueProfile`.
pub fn render_stadium_preview(
    prof: &VenueProfile,
    occupancy: f32,
    floodlight: bool,
    weather: usize,
    pitch_quality: u8,
) -> RgbaImage {
    let (w, h) = (640u32, 180u32);
    let seat = parse_rgb(&prof.seat);
    let accent = parse_rgb(&prof.accent);
    let steel = parse_rgb(&prof.steel);
    let eave = prof.stand.as_ref().map_or(38u32, |s| (s.eave as u32 / 2).clamp(12, 54));
    let span = prof.stand.as_ref().map_or(32u32, |s| (s.span as u32 / 2).clamp(12, 80));

    let mut img = RgbaImage::from_fn(w, h, |x, y| {
        // Sky / Horizon (y < 24)
        if y < 24 {
            let base = if floodlight { [12, 18, 38] } else { [96, 152, 214] };
            let f = y as f32 / 24.0;
            return Rgba([
                (base[0] as f32 * (0.8 + 0.2 * f)) as u8,
                (base[1] as f32 * (0.8 + 0.2 * f)) as u8,
                (base[2] as f32 * (0.85 + 0.15 * f)) as u8,
                255,
            ]);
        }
        // Roof fascia (24..24+eave/2)
        if y < 24 + eave / 2 {
            let rib = if x % span < 3 { 24i16 } else { 0 };
            return Rgba([
                (steel[0] as i16 + rib).clamp(0, 255) as u8,
                (steel[1] as i16 + rib).clamp(0, 255) as u8,
                (steel[2] as i16 + rib).clamp(0, 255) as u8,
                255,
            ]);
        }
        // Seating bowl (24+eave/2 .. 108)
        if y < 108 {
            let row = (y - 24) % 4;
            let stair = x % span < 4;
            if stair {
                return Rgba([58, 62, 68, 255]);
            }
            // Deterministic crowd fill based on occupancy
            let hash = ((x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503)) >> 24) as f32 / 255.0;
            if row == 0 {
                return Rgba([seat[0] / 2, seat[1] / 2, seat[2] / 2, 255]);
            }
            if hash < occupancy {
                let c = if (x + y) % 5 == 0 { accent } else if (x * 3 + y) % 7 == 0 { [235, 235, 235] } else { seat };
                return Rgba([c[0], c[1], c[2], 255]);
            }
            return Rgba([seat[0], seat[1], seat[2], 255]);
        }
        // Advertising boards / Front rail (108..118)
        if y < 118 {
            let seg = (x / 40) % 2;
            let c = if seg == 0 { accent } else { steel };
            return Rgba([c[0], c[1], c[2], 255]);
        }
        // Pitch turf with mowing pattern (prof.turf 0..3) & pitch quality (1..6)
        let py = y - 118;
        let stripe = match prof.turf {
            0 => (x / 28) % 2 == 0,
            1 => ((x / 28) + (py / 16)) % 2 == 0,
            2 => (py / 14) % 2 == 0,
            _ => ((x + py * 2) / 30) % 2 == 0,
        };
        let wear = (6u8.saturating_sub(pitch_quality.clamp(1, 6))) as i16 * 7;
        let base_g = if stripe { 142i16 } else { 126i16 } - wear;
        let base_r = if stripe { 44i16 } else { 38i16 } + wear;
        let base_b = if weather == 2 { 150i16 } else { 42i16 };
        let dim = if floodlight { -12 } else { 0 };
        Rgba([
            (base_r + dim).clamp(10, 230) as u8,
            (base_g + dim).clamp(20, 230) as u8,
            (base_b + dim).clamp(10, 235) as u8,
            255,
        ])
    });

    // Draw scaled custom layers (from 1280x142 into 640x71 at y_offset=24)
    for l in &prof.layers {
        let col = parse_rgb(&l.color);
        let rgba = Rgba([col[0], col[1], col[2], 255]);
        let x0 = (l.x / 2).min(w as u16 - 1);
        let x1 = (l.x2 / 2).min(w as u16 - 1);
        let y0 = (24 + l.y / 2).min(117) as u32;
        let y1 = (24 + l.y2 / 2).min(117) as u32;
        let (xa, xb) = (x0.min(x1) as u32, x0.max(x1) as u32);
        let (ya, yb) = (y0.min(y1), y0.max(y1));
        if l.kind == "rect" {
            for yy in ya..=yb {
                for xx in xa..=xb {
                    img.put_pixel(xx, yy, rgba);
                }
            }
        } else {
            let steps = (xb - xa).max(yb - ya).max(1);
            for s in 0..=steps {
                let t = s as f32 / steps as f32;
                let xx = (x0 as f32 + (x1 as f32 - x0 as f32) * t).round() as u32;
                let yy = (y0 as f32 + (y1 as f32 - y0 as f32) * t).round() as u32;
                if xx < w && yy < h {
                    img.put_pixel(xx, yy, rgba);
                }
            }
        }
    }
    img
}

impl StadiumEditorState {
    pub fn ensure_loaded(&mut self, pkg: &Package) -> Result<()> {
        if self.loaded_pkg_id != pkg.id() {
            self.archive = StadiumArchive::from_package(pkg)?;
            self.loaded_pkg_id = pkg.id().to_owned();
            self.selected_idx = 0;
            if self.preview_occupancy == 0.0 {
                self.preview_occupancy = 0.85;
                self.preview_pitch_quality = 5;
            }
        }
        Ok(())
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        game_root: &Path,
        pkg: &mut Package,
        dialogs: &mut DialogManager,
        completed: &mut Option<DialogResult>,
        shared_assets:bool,
    ) -> Result<Option<String>> {
        self.ensure_loaded(pkg)?;
        let mut status = None;

        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.selected_mode, 0, lang.t("Vereinsprofile|Club venues|Stadi club"));
            ui.selectable_value(&mut self.selected_mode, 1, lang.t("Finalstadien|Final venues|Stadi finali"));
            if shared_assets {ui.selectable_value(&mut self.selected_mode, 2, lang.t("Stadionbilder (HD/Classic)|Stadium images (HD/Classic)|Immagini stadio (HD/Classic)"));}
            if self.archive.is_none()
                && ui.button(lang.t("Stadien.zip neu anlegen|Create Stadien.zip|Crea Stadien.zip")).clicked()
            {
                let mut arch = StadiumArchive::empty();
                arch.venues.insert(
                    "standard-arena".into(),
                    VenueProfile {
                        name: "Standard-Arena".into(),
                        architecture: "stand".into(),
                        seat: "1f55a0".into(),
                        accent: "e0e6f0".into(),
                        steel: "6c7a89".into(),
                        turf: 0,
                        stand: Some(StandConfig {
                            roof: "concrete".into(),
                            front: "rail".into(),
                            horizon: "city".into(),
                            eave: 48,
                            span: 44,
                            posts: false,
                        }),
                        layers: Vec::new(),
                    },
                );
                arch.info.clubs.push(ClubVenueMap {
                    club_id: 0,
                    venue_id: "standard-arena".into(),
                    reference_capacity: 55000,
                    unlock_capacity: Some(54000),
                });
                if let Err(e) = arch.write_to_package(pkg) {
                    status = Some(format!("Fehler: {e}"));
                } else {
                    self.archive = Some(arch);
                    status = Some(lang.t("Stadien.zip angelegt|Created Stadien.zip|Stadien.zip creato").into());
                }
            }
        });
        ui.separator();

        if self.selected_mode == 2 {
            return self.stadium_images_ui(ui, lang, game_root, dialogs, completed);
        }

        let Some(arch) = &mut self.archive else {
            ui.label(lang.t(
                "Dieses Paket nutzt generische Stadien (kein Stadien.zip). Oben kannst du ein Stadien.zip anlegen.|This package uses generic stadiums (no Stadien.zip). Create one above.|Questo pacchetto usa stadi generici (nessun Stadien.zip). Creane uno sopra.",
            ));
            return Ok(status);
        };

        let mut modified = false;
        ui.horizontal_top(|ui| {
            // Left list
            ui.vertical(|ui| {
                ui.set_width(240.0);
                egui::ScrollArea::vertical().id_salt("stad_list").max_height(460.0).show(ui, |ui| {
                    if self.selected_mode == 0 {
                        for (i, c) in arch.info.clubs.iter().enumerate() {
                            let label = format!("#{:03}  {}", c.club_id, c.venue_id);
                            ui.selectable_value(&mut self.selected_idx, i, label);
                        }
                    } else {
                        for (i, f) in arch.info.finals.iter().enumerate() {
                            let label = format!("{}  →  {}", f.competition, f.venue_id);
                            ui.selectable_value(&mut self.selected_idx, i, label);
                        }
                    }
                });
            });
            ui.separator();

            // Right detail + live preview
            ui.vertical(|ui| {
                let venue_id = if self.selected_mode == 0 {
                    arch.info.clubs.get(self.selected_idx).map(|c| c.venue_id.clone())
                } else {
                    arch.info.finals.get(self.selected_idx).map(|f| f.venue_id.clone())
                };

                if let Some(vid) = venue_id {
                    let shared = arch.is_venue_shared(&vid);
                    if shared {
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                Color32::from_rgb(180, 95, 0),
                                lang.t("Geteiltes Profil – vor Einzeländerung duplizieren|Shared venue – duplicate before editing|Profilo condiviso – duplica prima di modificare"),
                            );
                            if ui.button(lang.t("Duplizieren|Duplicate|Duplica")).clicked() {
                                let new_id = format!("{vid}-{}", self.selected_idx + 1);
                                if let Some(orig) = arch.venues.get(&vid).cloned() {
                                    arch.venues.insert(new_id.clone(), orig);
                                    if self.selected_mode == 0 {
                                        if let Some(c) = arch.info.clubs.get_mut(self.selected_idx) {
                                            c.venue_id = new_id;
                                        }
                                    } else if let Some(f) = arch.info.finals.get_mut(self.selected_idx) {
                                        f.venue_id = new_id;
                                    }
                                    modified = true;
                                }
                            }
                        });
                    }

                    if self.selected_mode == 0 {
                        if let Some(c) = arch.info.clubs.get_mut(self.selected_idx) {
                            ui.horizontal(|ui| {
                                ui.label(lang.t("Referenzkapazität|Reference capacity|Capienza riferimento"));
                                if ui.add(egui::DragValue::new(&mut c.reference_capacity).range(1000..=150000).speed(500)).changed() {
                                    modified = true;
                                }
                                let mut unlock = c.unlock_capacity.unwrap_or(54000);
                                ui.label(lang.t("Freischaltgrenze|Unlock capacity|Soglia sblocco"));
                                if ui.add(egui::DragValue::new(&mut unlock).range(1000..=150000).speed(500)).changed() {
                                    c.unlock_capacity = Some(unlock);
                                    modified = true;
                                }
                            });
                        }
                    }

                    if let Some(prof) = arch.venues.get_mut(&vid) {
                        ui.horizontal(|ui| {
                            ui.label(lang.t("Name|Name|Nome"));
                            if ui.text_edit_singleline(&mut prof.name).changed() {
                                modified = true;
                            }
                            ui.label(lang.t("Architektur|Architecture|Architettura"));
                            egui::ComboBox::from_id_salt("stad_arch")
                                .selected_text(&prof.architecture)
                                .show_ui(ui, |ui| {
                                    for a in ARCHITECTURES {
                                        if ui.selectable_value(&mut prof.architecture, a.into(), a).changed() {
                                            if a == "stand" && prof.stand.is_none() {
                                                prof.stand = Some(StandConfig {
                                                    roof: "concrete".into(),
                                                    front: "rail".into(),
                                                    horizon: "city".into(),
                                                    eave: 48,
                                                    span: 44,
                                                    posts: false,
                                                });
                                            } else if a != "stand" {
                                                prof.stand = None;
                                            }
                                            modified = true;
                                        }
                                    }
                                });
                        });

                        ui.horizontal(|ui| {
                            if hex_edit(ui, lang.t("Sitze|Seats|Sedili"), &mut prof.seat) { modified = true; }
                            if hex_edit(ui, lang.t("Akzent|Accent|Accento"), &mut prof.accent) { modified = true; }
                            if hex_edit(ui, lang.t("Stahl|Steel|Acciaio"), &mut prof.steel) { modified = true; }
                            ui.label(lang.t("Rasenmuster|Turf|Erba"));
                            if ui.add(egui::DragValue::new(&mut prof.turf).range(0..=3)).changed() {
                                modified = true;
                            }
                        });

                        if let Some(stand) = &mut prof.stand {
                            ui.horizontal(|ui| {
                                ui.label(lang.t("Dach|Roof|Tetto"));
                                egui::ComboBox::from_id_salt("st_roof").selected_text(&stand.roof).show_ui(ui, |ui| {
                                    for r in ROOFS { if ui.selectable_value(&mut stand.roof, r.into(), r).changed() { modified = true; } }
                                });
                                ui.label(lang.t("Front|Front|Fronte"));
                                egui::ComboBox::from_id_salt("st_front").selected_text(&stand.front).show_ui(ui, |ui| {
                                    for f in FRONTS { if ui.selectable_value(&mut stand.front, f.into(), f).changed() { modified = true; } }
                                });
                                ui.label(lang.t("Horizont|Horizon|Orizzonte"));
                                egui::ComboBox::from_id_salt("st_hor").selected_text(&stand.horizon).show_ui(ui, |ui| {
                                    for h in HORIZONS { if ui.selectable_value(&mut stand.horizon, h.into(), h).changed() { modified = true; } }
                                });
                            });
                            ui.horizontal(|ui| {
                                ui.label("eave");
                                if ui.add(egui::Slider::new(&mut stand.eave, 20..=94)).changed() { modified = true; }
                                ui.label("span");
                                if ui.add(egui::Slider::new(&mut stand.span, 24..=160)).changed() { modified = true; }
                                if ui.checkbox(&mut stand.posts, lang.t("Stützen|Posts|Pilastri")).changed() { modified = true; }
                            });
                        }

                        // Live Pixel-HD Preview controls
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.strong(lang.t("Spielszenenvorschau|Live scene preview|Anteprima scena"));
                            ui.add(egui::Slider::new(&mut self.preview_occupancy, 0.05..=1.0).text(lang.t("Auslastung|Occupancy|Affluenza")));
                            ui.checkbox(&mut self.preview_floodlight, lang.t("Flutlicht|Floodlight|Riflettori"));
                            ui.add(egui::Slider::new(&mut self.preview_pitch_quality, 1..=6).text(lang.t("Rasen|Pitch|Campo")));
                        });

                        let img = render_stadium_preview(
                            prof,
                            self.preview_occupancy,
                            self.preview_floodlight,
                            self.preview_weather,
                            self.preview_pitch_quality,
                        );
                        let tex = ui.ctx().load_texture(
                            "stadium_live_preview",
                            egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()),
                            egui::TextureOptions::NEAREST,
                        );
                        ui.add(egui::Image::new(&tex).fit_to_exact_size(vec2(640.0, 180.0)));
                    }
                }
            });
        });

        if modified {
            if let Some(arch) = &mut self.archive {
                arch.write_to_package(pkg)?;
                status = Some(lang.t("Stadionprofil im Paket vorgemerkt|Stadium profile staged in package|Profilo stadio aggiornato").into());
            }
        }
        Ok(status)
    }

    fn stadium_images_ui(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        game_root: &Path,
        dialogs: &mut DialogManager,
        completed: &mut Option<DialogResult>,
    ) -> Result<Option<String>> {
        let mut status = None;
        ui.horizontal(|ui| {
            ui.label(lang.t("Größenklasse|Size tier|Classe"));
            for i in 0..4 {
                ui.selectable_value(&mut self.img_tier, i, format!("stands-{i}"));
            }
            ui.separator();
            ui.label(lang.t("Zustand|Condition|Stato"));
            for s in 0..3 {
                ui.selectable_value(&mut self.img_state, s, format!("#{}", s + 1));
            }
        });

        let rel_hd = format!("stadium/stands-{}.webp", self.img_tier);
        let hd_path = game_root.join("assets/HD").join(&rel_hd);
        if hd_path.is_file() {
            let atlas = decode_image("webp", &fs::read(&hd_path)?)?;
            let tile_h = atlas.height() / 3;
            let rect = [0, self.img_state as u32 * tile_h, atlas.width(), tile_h];
            let tile = image::imageops::crop_imm(&atlas, rect[0], rect[1], rect[2], rect[3]).to_image();

            if let Some(dst) = take_dialog(completed, "stad_export_hd") {
                fs::write(dst, encode_png(&tile)?)?;
                status = Some("PNG exportiert".into());
            }
            if let Some(src) = take_dialog(completed, "stad_replace_hd") {
                let repl = decode_image(&src.display().to_string(), &fs::read(&src)?)?;
                let updated = replace_atlas_tile(&atlas, &repl, rect, true)?;
                write_hd_asset_and_manifest(game_root, &rel_hd, &encode_webp(&updated)?)?;
                status = Some(lang.t("HD-Stadionbild + Manifest aktualisiert|HD stadium image + manifest updated|Immagine stadio HD aggiornata").into());
            }
            if let Some(classic_zip) = active_classic_archive(game_root) {
                let pic_num = 9 + self.img_tier * 3 + self.img_state;
                let rel_classic = format!("pictures/{pic_num}.png");
                if let Some(src) = take_dialog(completed, "stad_replace_classic") {
                    let entries = read_zip_entries(&fs::read(&classic_zip)?)?;
                    if let Some(orig_png) = entries.get(&rel_classic) {
                        let (orig_rgba, pal) = decode_indexed_png_palette(orig_png)?;
                        let repl = decode_image(&src.display().to_string(), &fs::read(&src)?)?;
                        let fitted = crate::assets_io::fit_image(&repl, orig_rgba.width(), orig_rgba.height(), true);
                        let indexed = encode_classic_indexed_png(&fitted, &pal, None)?;
                        update_classic_archive_entry(&classic_zip, &rel_classic, indexed)?;
                        status = Some(lang.t("Classic-Stadionbild mit Originalpalette gespeichert|Classic stadium saved with original palette|Stadio Classic salvato").into());
                    }
                }
            }

            ui.horizontal(|ui| -> Result<()> {
                if ui.button(lang.t("HD-Ausschnitt exportieren (PNG)|Export HD tile (PNG)|Esporta HD (PNG)")).clicked() {
                    dialogs.save_file("stad_export_hd", format!("stands-{}-{}.png", self.img_tier, self.img_state), None);
                }
                if ui.button(lang.t("HD-Ausschnitt ersetzen (PNG/WebP)|Replace HD tile (PNG/WebP)|Sostituisci HD (PNG/WebP)")).clicked() {
                    dialogs.open_file("stad_replace_hd", &["png", "webp"], None);
                }
                if active_classic_archive(game_root).is_some() {
                    if ui.button(lang.t("Classic-Stadionbild ersetzen|Replace Classic stadium image|Sostituisci stadio Classic")).clicked() {
                        dialogs.open_file("stad_replace_classic", &["png", "webp"], None);
                    }
                }
                Ok(())
            }).inner?;

            let tex = ui.ctx().load_texture(
                "stad_hd_tile",
                egui::ColorImage::from_rgba_unmultiplied([tile.width() as usize, tile.height() as usize], tile.as_raw()),
                egui::TextureOptions::LINEAR,
            );
            ui.add(egui::Image::new(&tex).fit_to_exact_size(vec2(560.0, 260.0)));
        } else {
            ui.weak(format!("Nicht gefunden: {}", hd_path.display()));
        }
        Ok(status)
    }
}
