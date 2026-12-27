//! BMP 2.0 Stadium Editor (`Stadien.zip` Format 2) with live Pixel-HD preview
//! and direct HD/Classic stadium image import/export.

use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Color32, Ui, vec2};
use image::RgbaImage;
use crate::hd::pixel2::{clubs::PreviewPack,Competition,Renderer,Venue,Weather};
use bmp_game::scene_kits;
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
    pub preview_weather: usize, // Weather::ALL
    pub preview_pitch_quality: u8, // 1..=6
    cache: Option<((u32,u32,Venue),egui::TextureHandle)>,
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

pub fn stadium_data(pkg:&Package)->Option<&[u8]>{
    pkg.entries.get(pkg.manifest["stadiums"].as_str()?).map(Vec::as_slice)
}

pub fn render_stadium_preview(pkg:&Package,v:Venue)->Result<RgbaImage>{
    let set=PreviewPack::read(stadium_data(pkg).context("Stadien.zip fehlt")?).context("Stadien.zip ungültig")?;
    let home=v.club.unwrap_or(0) as usize;
    let kits=pkg.entries.get("kits.json")
        .and_then(|b|scene_kits::parse_kits(std::str::from_utf8(b).ok()?).ok())
        .and_then(|rows|Some(scene_kits::pair_colours(rows.get(home)?.as_ref()?,rows.get(usize::from(home==0))?.as_ref()?)));
    set.render(||{
        ensure!(v.profile().is_some(),"Stadionprofil ungültig oder nicht zugeordnet");
        let img=Renderer::at(kits,v).stadium_panorama();
        RgbaImage::from_raw(img.width(),img.height(),img.take()).context("Pixel-HD")
    })
}

pub fn show_panorama(ui:&mut Ui,tex:&egui::TextureHandle){
    let w=ui.available_width().min(tex.size_vec2().x);
    ui.image((tex.id(),tex.size_vec2()*(w/tex.size_vec2().x)));
}

pub fn classic_stand(tier:usize,state:usize)->String{
    format!("stadium/{:03}.png",9+tier*3+state)
}

pub fn stand_rect(atlas:&RgbaImage,state:usize)->Result<[u32;4]>{
    let h=atlas.height()/3;
    ensure!(state<3 && h>12,"Ungültiger Stadionatlas");
    // Match hd/facilities.rs, excluding the six guard rows on either edge.
    Ok([0,state as u32*h+6,atlas.width(),h-12])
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

        let old_mode=self.selected_mode;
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

        if self.selected_mode!=old_mode{self.selected_idx=0;}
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
            egui::ScrollArea::vertical().id_salt("stadium_detail").show(ui, |ui| {
                ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                let venue_id = if self.selected_mode == 0 {
                    arch.info.clubs.get(self.selected_idx).map(|c| c.venue_id.clone())
                } else {
                    arch.info.finals.get(self.selected_idx).map(|f| f.venue_id.clone())
                };

                if let Some(vid) = venue_id {
                    let shared = arch.is_venue_shared(&vid);
                    if shared {
                        ui.horizontal_wrapped(|ui| {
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
                            ui.horizontal_wrapped(|ui| {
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
                        ui.horizontal_wrapped(|ui| {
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

                        ui.horizontal_wrapped(|ui| {
                            if hex_edit(ui, lang.t("Sitze|Seats|Sedili"), &mut prof.seat) { modified = true; }
                            if hex_edit(ui, lang.t("Akzent|Accent|Accento"), &mut prof.accent) { modified = true; }
                            if hex_edit(ui, lang.t("Stahl|Steel|Acciaio"), &mut prof.steel) { modified = true; }
                            ui.label(lang.t("Rasenmuster|Turf|Erba"));
                            if ui.add(egui::DragValue::new(&mut prof.turf).range(0..=3)).changed() {
                                modified = true;
                            }
                        });

                        if let Some(stand) = &mut prof.stand {
                            ui.horizontal_wrapped(|ui| {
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
                            ui.horizontal_wrapped(|ui| {
                                ui.label("eave");
                                if ui.add(egui::Slider::new(&mut stand.eave, 20..=94)).changed() { modified = true; }
                                ui.label("span");
                                if ui.add(egui::Slider::new(&mut stand.span, 24..=160)).changed() { modified = true; }
                                if ui.checkbox(&mut stand.posts, lang.t("Stützen|Posts|Pilastri")).changed() { modified = true; }
                            });
                        }

                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(lang.t("Spielszenenvorschau|Live scene preview|Anteprima scena"));
                            ui.add(egui::Slider::new(&mut self.preview_occupancy, 0.0..=1.0).text(lang.t("Auslastung|Occupancy|Affluenza")));
                            ui.checkbox(&mut self.preview_floodlight, lang.t("Flutlicht|Floodlight|Riflettori"));
                            ui.add(egui::Slider::new(&mut self.preview_pitch_quality, 1..=6).text(lang.t("Zustand|Condition|Stato")));
                            let labels=[lang.t("Klar|Clear|Sereno"),lang.t("Bewölkt|Cloudy|Nuvoloso"),lang.t("Regen|Rain|Pioggia"),lang.t("Schnee|Snow|Neve"),lang.t("Nebel|Fog|Nebbia")];
                            egui::ComboBox::from_id_salt("stad_weather").show_index(ui,&mut self.preview_weather,labels.len(),|i|labels[i]);
                        });
                        let mut v=if self.selected_mode==0{
                            let c=&arch.info.clubs[self.selected_idx];
                            let mut v=Venue::from_match(c.reference_capacity,self.preview_pitch_quality,Competition::Liga);
                            v.club=Some(c.club_id as u8);
                            v
                        }else{
                            let comp=match arch.info.finals[self.selected_idx].competition.as_str(){
                                "dfb"=>Competition::Dfb,"champions"=>Competition::Champions,"europa"=>Competition::Europa,_=>Competition::Conference
                            };
                            let mut v=Venue::from_match(60000,self.preview_pitch_quality,comp);
                            v.final_match=true;
                            v
                        };
                        v.lights=Some(self.preview_floodlight);
                        v.fill=(self.preview_occupancy*100.).round() as u8;
                        v.weather=Weather::ALL[self.preview_weather];
                        if modified{ui.ctx().request_repaint();}
                        let key=(stadium_data(pkg).map_or(0,crc32fast::hash),pkg.entries.get("kits.json").map_or(0,|b|crc32fast::hash(b)),v);
                        if self.cache.as_ref().is_none_or(|(k,_)|*k!=key){
                            self.cache=None;
                            match render_stadium_preview(pkg,v){
                                Ok(img)=>{
                                    let tex=ui.ctx().load_texture("stadium_live_preview",egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw()),egui::TextureOptions::NEAREST);
                                    self.cache=Some((key,tex));
                                }
                                Err(err)=>{ui.colored_label(Color32::LIGHT_RED,err.to_string());}
                            }
                        }
                        if let Some((_,tex))=&self.cache{show_panorama(ui,tex);}
                    }
                }
                });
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
            let rect=stand_rect(&atlas,self.img_state)?;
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
                let rel_classic=classic_stand(self.img_tier,self.img_state);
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

            ui.horizontal_wrapped(|ui| -> Result<()> {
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
            let w=ui.available_width().min(690.).min(ui.available_height().max(180.)*138./81.);
            ui.add(egui::Image::new(&tex).maintain_aspect_ratio(false).fit_to_exact_size(vec2(w,w*81./138.)));
        } else {
            ui.weak(format!("Nicht gefunden: {}", hd_path.display()));
        }
        Ok(status)
    }
}

#[cfg(test)]
#[test]
fn stadium_package_preview() -> Result<()> {
    let path=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/packages/bundesliga-26-27.bmpdata");
    let pkg=Package::open(&path)?;
    let pack=PreviewPack::read(stadium_data(&pkg).unwrap()).unwrap();
    let mut count=0;
    for (id,_) in pack.names(){
        let mut v=Venue::default();
        if id<200{v.club=Some(id)}else{
            v.final_match=true;
            v.competition=Competition::ALL[usize::from(id-200)];
        }
        let img=render_stadium_preview(&pkg,v)?;
        assert_eq!(img.dimensions(),(1280,448));
        if let Some(dir)=std::env::var_os("BMP_STADIUM_QA"){
            if [0,1,2,201,204].contains(&id){img.save(Path::new(&dir).join(format!("stad-{id}.png")))?}
        }
        count+=1;
    }
    let archive=StadiumArchive::from_package(&pkg)?.unwrap();
    assert_eq!(count,archive.info.clubs.len()+archive.info.finals.len());
    if let Some(root)=std::env::var_os("BMP_EDITOR_TEST_ROOT"){
        for tier in 0..4{
            let raw=fs::read(Path::new(&root).join(format!("assets/HD/stadium/stands-{tier}.webp")))?;
            let img=decode_image("stands.webp",&raw)?;
            for state in 0..3{
                let [_,y,w,h]=stand_rect(&img,state)?;
                assert_eq!(y,6+state as u32*img.height()/3);
                assert_eq!(w,img.width());
                assert_eq!(h+12,img.height()/3);
            }
        }
    }
    Ok(())
}
