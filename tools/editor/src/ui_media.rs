//! Media UI tabs for BMP 2.0: Crests (`Wappen.zip`), Manager Portraits (`managers/05..30.webp`),
//! and Shared HD + Classic Graphics (`bmp-assets/2` with side-by-side compare & tile replace).

use anyhow::Result;
use eframe::egui::{self, Ui, vec2};
use image::imageops;
use std::{fs, path::Path};

use crate::{
    assets_io::{
        active_classic_archive, decode_image, decode_indexed_png_palette,
        encode_classic_indexed_png, encode_png, encode_webp, fit_image, package_portraits,
        read_package_crest, read_zip_entries, remove_package_portrait, render_crest_classic_like_game,
        render_crest_like_game, replace_atlas_tile, replace_package_crest, set_package_portrait,
        update_classic_archive_entry, write_hd_asset_and_manifest,
    },
    dialogs::{DialogKind, DialogManager, DialogResult},
    i18n::Lang,
    packages::Package,
    theme,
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

#[derive(Default)]
pub struct MediaUiState {
    pub previews: std::collections::HashMap<String,(u32,egui::TextureHandle)>,
    pub crest_slot: usize,
    pub portrait_slot: u8,
    pub hd_files: Vec<String>,
    pub hd_selected: usize,
    pub tile_idx: usize,
    pub loaded_root: String,
}

impl MediaUiState {
    fn preview(&mut self, ui:&Ui, key:&str, bytes:&[u8], side:u32) -> Result<egui::TextureHandle> {
        let checksum = crc32fast::hash(bytes);
        if let Some((hash,tex)) = self.previews.get(key) {
            if *hash == checksum { return Ok(tex.clone()); }
        }
        let image = decode_image(key,bytes)?;
        let (w,h) = image.dimensions();
        let longest = w.max(h);
        let img = if longest > side {
            imageops::thumbnail(&image,(side*w/longest).max(1),(side*h/longest).max(1))
        } else { image };
        let tex = ui.ctx().load_texture(key,
            egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw()),
            egui::TextureOptions::LINEAR);
        self.previews.insert(key.to_owned(),(checksum,tex.clone()));
        Ok(tex)
    }
}

pub enum MediaAction {
    None,
    BackToClub(usize),
}

pub fn crests_tab(
    ui: &mut Ui,
    lang: Lang,
    pkg: &mut Package,
    state: &mut MediaUiState,
    dialogs: &mut DialogManager,
    completed: &mut Option<DialogResult>,
) -> Result<(MediaAction, Option<String>)> {
    let mut action = MediaAction::None;
    let mut status = None;
    let kits = pkg.json("kits.json").ok();

    let avail_h = (ui.available_height() - 4.0).max(400.0);
    ui.horizontal_top(|ui| -> Result<()> {
        ui.vertical(|ui| {
            ui.set_width(250.0);
            theme::card_frame().show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(224.0);
                    ui.set_min_height(avail_h - 24.0);
                    theme::section_heading(ui, lang.t("Wappen (200)|Crests (200)|Stemmi (200)"));
                    theme::rule(ui);
                    egui::ScrollArea::vertical().id_salt("crest_list").max_height((avail_h - 68.0).max(200.0)).show(ui, |ui| {
                        for i in 0..200 {
                            let cname = kits
                                .as_ref()
                                .and_then(|k| k[i]["name"].as_str())
                                .unwrap_or("Club");
                            ui.selectable_value(&mut state.crest_slot, i, format!("{i:03}  {cname}"));
                        }
                    });
                });
            });
        });
        ui.add_space(6.0);

        let right_w = (ui.available_width() - 4.0).max(440.0);
        ui.vertical(|ui| -> Result<()> {
            ui.set_width(right_w);
            theme::card_frame().show(ui, |ui| -> Result<()> {
                ui.vertical(|ui| -> Result<()> {
                    ui.set_width((right_w - 24.0).max(400.0));
                    ui.set_min_height(avail_h - 24.0);
                    let slot = state.crest_slot.min(199);
                    let cname = kits
                        .as_ref()
                        .and_then(|k| k[slot]["name"].as_str())
                        .unwrap_or("Club");
                    ui.horizontal(|ui| {
                        ui.heading(format!("#{slot:03} · {cname}"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(theme::gold_button(lang.t("Zum Verein|Back to club|Torna al club"))).clicked() {
                                action = MediaAction::BackToClub(slot);
                            }
                        });
                    });

                    if let Ok((rel, bytes)) = read_package_crest(pkg, slot) {
                        ui.label(egui::RichText::new(format!("{rel} · {} Bytes", bytes.len())).color(theme::HD_MUTED));
                        let img = render_crest_like_game(&rel, &bytes, 228)?;

                        if let Some(dst) = take_dialog(completed, "crest_export_orig") {
                            fs::write(dst, &bytes)?;
                            status = Some("Wappen exportiert".into());
                        }
                        if let Some(dst) = take_dialog(completed, "crest_export_png") {
                            fs::write(dst, encode_png(&img)?)?;
                            status = Some("PNG exportiert".into());
                        }
                        if let Some(src) = take_dialog(completed, "crest_replace") {
                            let ext = src.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
                            replace_package_crest(pkg, slot, &ext, fs::read(&src)?)?;
                            status = Some(lang.t("Wappen aktualisiert (im Paket vorgemerkt)|Crest updated (staged)|Stemma aggiornato").into());
                        }

                        ui.add_space(4.0);
                        ui.horizontal(|ui| -> Result<()> {
                            if ui.button(lang.t("Exportieren (Original)|Export (Original)|Esporta (Originale)")).clicked() {
                                dialogs.save_file("crest_export_orig", rel.rsplit('/').next().unwrap_or("crest.svg"), None);
                            }
                            if ui.button(lang.t("Als PNG exportieren|Export PNG|Esporta PNG")).clicked() {
                                dialogs.save_file("crest_export_png", format!("{slot:03}.png"), None);
                            }
                            if ui.add(theme::primary_button(lang.t("Ersetzen (SVG/PNG/WebP)|Replace (SVG/PNG/WebP)|Sostituisci (SVG/PNG/WebP)"))).clicked() {
                                dialogs.open_file("crest_replace", &["svg", "png", "webp"], None);
                            }
                            Ok(())
                        }).inner?;

                        theme::rule(ui);
                        ui.add_space(6.0);
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new("HD (Spielansicht)").color(theme::HD_SKY).strong());
                                ui.add_space(4.0);
                                let tex = ui.ctx().load_texture(
                                    format!("crest_hd_{slot}_{}", bytes.len()),
                                    egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()),
                                    egui::TextureOptions::LINEAR,
                                );
                                theme::hd_crest_frame(ui, Some(&tex), 220.0, true, false);
                            });
                            ui.add_space(24.0);
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new("Classic (38×38 · 1.PAL)").color(theme::HD_MUTED).strong());
                                ui.add_space(4.0);
                                if let Ok(small) = render_crest_classic_like_game(&rel, &bytes) {
                                    let tex = ui.ctx().load_texture(
                                        format!("crest_cl_{slot}_{}", bytes.len()),
                                        egui::ColorImage::from_rgba_unmultiplied([38, 38], small.as_raw()),
                                        egui::TextureOptions::NEAREST,
                                    );
                                    theme::hd_crest_frame(ui, Some(&tex), 152.0, false, false);
                                }
                            });
                        });
                    } else {
                        ui.colored_label(theme::HD_RED, "Wappen nicht in Wappen.zip gefunden");
                    }
                    Ok(())
                }).inner
            }).inner?;
            Ok(())
        }).inner?;
        Ok(())
    }).inner?;

    Ok((action, status))
}

pub fn portraits_tab(
    ui: &mut Ui,
    lang: Lang,
    pkg: &mut Package,
    state: &mut MediaUiState,
    dialogs: &mut DialogManager,
    completed: &mut Option<DialogResult>,
) -> Result<Option<String>> {
    let mut status = None;
    if state.portrait_slot < 5 || state.portrait_slot > 30 {
        state.portrait_slot = 5;
    }
    if let Some(src) = take_dialog(completed, "portrait_import") {
        let img = decode_image(&src.display().to_string(), &fs::read(&src)?)?;
        let key = set_package_portrait(pkg, state.portrait_slot, &img)?;
        status = Some(format!("Porträt {key} importiert (621×621 WebP)"));
    }
    let list = package_portraits(pkg);

    ui.horizontal(|ui| -> Result<()> {
        ui.strong(format!("{} ({} / 26)", lang.t("Managerporträts (Plätze 5–30)|Manager portraits (slots 5–30)|Ritratti manager (5–30)"), list.len()));
        ui.separator();
        ui.label("Slot");
        ui.add(egui::DragValue::new(&mut state.portrait_slot).range(5..=30));
        if ui.button(lang.t("Importieren (PNG/WebP)|Import (PNG/WebP)|Importa (PNG/WebP)")).clicked() {
            dialogs.open_file("portrait_import", &["png", "webp", "jpg", "jpeg"], None);
        }
        Ok(())
    }).inner?;
    ui.separator();

    let columns = ((ui.available_width()/157.) as usize).clamp(1,6);
    egui::ScrollArea::vertical().id_salt("portraits_grid").max_height(500.0).show(ui, |ui| -> Result<()> {
        egui::Grid::new("pgrid").spacing(vec2(12.0, 12.0)).show(ui, |ui| -> Result<()> {
            for (idx, key) in list.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.strong(key);
                    if let Some(bytes) = pkg.entries.get(key) {
                        if let Ok(tex) = state.preview(ui,key,bytes,220) {
                            ui.add(egui::Image::new(&tex).fit_to_exact_size(vec2(110.0, 110.0)));
                        }
                        let export_tag = format!("portrait_export:{key}");
                        if let Some(dst) = take_dialog(completed, &export_tag) {
                            if let Ok(img) = decode_image("webp", &bytes) {
                                if let Ok(png) = encode_png(&img) {
                                    let _ = fs::write(dst, png);
                                    status = Some("PNG exportiert".into());
                                }
                            }
                        }
                        ui.horizontal(|ui| {
                            if ui.small_button("PNG").clicked() {
                                dialogs.save_file(export_tag.clone(), format!("{}.png", key.replace('/', "_")), None);
                            }
                            if ui.small_button("×").clicked() {
                                if remove_package_portrait(pkg, key).is_ok() {
                                    status = Some(format!("{key} entfernt"));
                                }
                            }
                        });
                    }
                });
                if (idx + 1) % columns == 0 {
                    ui.end_row();
                }
            }
            Ok(())
        }).inner?;
        Ok(())
    }).inner?;

    Ok(status)
}

pub fn graphics_tab(
    ui: &mut Ui,
    lang: Lang,
    game_root: &Path,
    pkg: Option<&mut Package>,
    state: &mut MediaUiState,
    dialogs: &mut DialogManager,
    completed: &mut Option<DialogResult>,
) -> Result<Option<String>> {
    let mut status = None;
    let root_s = game_root.display().to_string();
    if state.loaded_root != root_s {
        state.hd_files.clear();
        let hd_dir = game_root.join("assets/HD");
        if hd_dir.is_dir() {
            collect_rel_assets(&hd_dir, &hd_dir, &mut state.hd_files);
            state.hd_files.sort();
        }
        state.hd_selected = 0;
        state.loaded_root = root_s;
    }

    ui.horizontal_top(|ui| -> Result<()> {
        ui.vertical(|ui| {
            ui.set_width(250.0);
            ui.strong("assets/HD + presentation");
            egui::ScrollArea::vertical().id_salt("hd_list").max_height(520.0).show(ui, |ui| {
                if ui.selectable_value(&mut state.hd_selected, 0, "[Paket] presentation").clicked() {
                    state.tile_idx = 0;
                }
                for (i, rel) in state.hd_files.iter().enumerate() {
                    if ui.selectable_value(&mut state.hd_selected, i + 1, rel).clicked() {
                        state.tile_idx = 0;
                    }
                }
            });
        });
        ui.separator();

        ui.vertical(|ui| -> Result<()> {
            if state.hd_selected == 0 {
                // Package trophies.webp (5-tile horizontal atlas!)
                if let Some(p) = pkg {
                    if p.entries.contains_key("presentation/trophies/league.webp") {
                        let choices = ["league", "cup", "champions", "conference", "europa", "flag.svg"];
                        state.tile_idx = state.tile_idx.min(choices.len()-1);
                        ui.horizontal_wrapped(|ui| {
                            for (i,key) in choices.iter().enumerate() {
                                ui.selectable_value(&mut state.tile_idx, i, *key);
                            }
                        });
                        let name = choices[state.tile_idx];
                        let flag = name == "flag.svg";
                        let path = if flag { "presentation/flag.svg".to_owned() }
                            else { format!("presentation/trophies/{name}.webp") };
                        let export = format!("export_{name}");
                        let replace = format!("replace_{name}");
                        if let Some(file) = take_dialog(completed, &replace) {
                            let bytes = fs::read(&file)?;
                            let raw = if flag {
                                anyhow::ensure!(bytes.len() <= 524288 && !bytes.starts_with(&[31,139]), "SVG max. 512 KiB");
                                decode_image("svg", &bytes)?;
                                let mut pres = p.json("presentation/pre-match.json")?;
                                pres["flagSvg"] = serde_json::json!(path);
                                p.set_json("presentation/pre-match.json", &pres)?;
                                bytes
                            } else {
                                let img = decode_image(&file.display().to_string(), &bytes)?;
                                anyhow::ensure!(img.width() <= img.height() && img.height() <= 2048
                                    && img.pixels().any(|pix| pix[3] > 0) && img.pixels().any(|pix| pix[3] < 255),
                                    "PNG/WebP, alpha, width <= height <= 2048");
                                encode_webp(&img)?
                            };
                            p.entries.insert(path.clone(), raw);
                            p.dirty = true;
                        }
                        if ui.button(lang.t("Ersetzen|Replace|Sostituisci")).clicked() {
                            let ext: &[&str] = if flag { &["svg"] } else { &["png","webp"] };
                            dialogs.open_file(&replace, ext, None);
                        }
                        if let Some(raw) = p.entries.get(&path) {
                            if ui.button(lang.t("Exportieren|Export|Esporta")).clicked() {
                                dialogs.save_file(&export, path.rsplit('/').next().unwrap(), None);
                            }
                            if let Some(dst) = take_dialog(completed, &export) {
                                fs::write(dst, raw)?;
                            }
                            let tex = state.preview(ui,&path,raw,640)?;
                            ui.add(egui::Image::new(&tex).max_size(vec2(640.0,320.0)));
                        }
                        return Ok(());
                    }
                    if let Some(raw) = p.entries.get("presentation/trophies.webp").cloned() {
                        let atlas = decode_image("webp", &raw)?;
                        ui.heading("presentation/trophies.webp (5 Trophäen)");
                        ui.add(egui::Slider::new(&mut state.tile_idx, 0..=5).text(lang.t("Ausschnitt (0=alle, 1..5)|Tile (0=all, 1..5)|Parte (0=tutte)")));
                        let rect = if state.tile_idx == 0 {
                            [0, 0, atlas.width(), atlas.height()]
                        } else {
                            let tw = atlas.width() / 5;
                            [(state.tile_idx as u32 - 1) * tw, 0, tw, atlas.height()]
                        };
                        let tile = imageops::crop_imm(&atlas, rect[0], rect[1], rect[2], rect[3]).to_image();
                        if let Some(dst) = take_dialog(completed, "trophy_export") {
                            fs::write(dst, encode_png(&tile)?)?;
                            status = Some("PNG exportiert".into());
                        }
                        if let Some(src) = take_dialog(completed, "trophy_replace") {
                            let repl = decode_image(&src.display().to_string(), &fs::read(&src)?)?;
                            let updated = replace_atlas_tile(&atlas, &repl, rect, false)?;
                            p.entries.insert("presentation/trophies.webp".into(), encode_webp(&updated)?);
                            p.dirty = true;
                            status = Some(lang.t("Trophäenbild im Paket aktualisiert|Trophies updated in package|Trofei aggiornati").into());
                        }
                        ui.horizontal(|ui| -> Result<()> {
                            if ui.button(lang.t("Exportieren (PNG)|Export (PNG)|Esporta (PNG)")).clicked() {
                                dialogs.save_file("trophy_export", "trophy.png", None);
                            }
                            if ui.button(lang.t("Ausschnitt ersetzen (PNG/WebP)|Replace tile (PNG/WebP)|Sostituisci (PNG/WebP)")).clicked() {
                                dialogs.open_file("trophy_replace", &["png", "webp"], None);
                            }
                            Ok(())
                        }).inner?;
                        let tex = ui.ctx().load_texture(
                            format!("tr_{}_{}", state.tile_idx, raw.len()),
                            egui::ColorImage::from_rgba_unmultiplied([tile.width() as usize, tile.height() as usize], tile.as_raw()),
                            egui::TextureOptions::LINEAR,
                        );
                        ui.add(egui::Image::new(&tex).max_size(vec2(640.0, 320.0)));
                    }
                }
                return Ok(());
            }

            if let Some(rel) = state.hd_files.get(state.hd_selected - 1).cloned() {
                let full = game_root.join("assets/HD").join(&rel);
                let raw = fs::read(&full)?;
                let img = decode_image(&rel, &raw)?;
                ui.heading(&rel);

                // Atlas tile grid detection
                let (cols, rows) = atlas_grid(&rel);
                let total_tiles = (cols * rows) as usize;
                if total_tiles > 1 {
                    state.tile_idx = state.tile_idx.min(total_tiles);
                    ui.add(egui::Slider::new(&mut state.tile_idx, 0..=total_tiles).text(lang.t("Teilbild (0=alle)|Tile (0=all)|Parte (0=tutte)")));
                } else {
                    state.tile_idx = 0;
                }
                let stadium=rel.rsplit('/').next().is_some_and(|s|s.starts_with("stands-")) && state.tile_idx>0;
                let rect = if stadium{
                    crate::stadium_editor::stand_rect(&img,state.tile_idx-1)?
                }else if state.tile_idx == 0 || total_tiles <= 1 {
                    [0, 0, img.width(), img.height()]
                } else {
                    let k = state.tile_idx as u32 - 1;
                    let tw = img.width() / cols;
                    let th = img.height() / rows;
                    [(k % cols) * tw, (k / cols) * th, tw, th]
                };
                let tile = imageops::crop_imm(&img, rect[0], rect[1], rect[2], rect[3]).to_image();

                if let Some(dst) = take_dialog(completed, "hd_export") {
                    fs::write(dst, encode_png(&tile)?)?;
                    status = Some("PNG exportiert".into());
                }
                if let Some(src) = take_dialog(completed, "hd_replace") {
                    let new_bytes = if rel.to_ascii_lowercase().ends_with(".svg") {
                        let b = fs::read(&src)?;
                        let _ = decode_image("svg", &b)?;
                        b
                    } else {
                        let repl = decode_image(&src.display().to_string(), &fs::read(&src)?)?;
                        let updated = replace_atlas_tile(&img, &repl, rect, false)?;
                        encode_webp(&updated)?
                    };
                    write_hd_asset_and_manifest(game_root, &rel, &new_bytes)?;
                    status = Some(lang.t("HD-Asset + assets/HD/manifest.json aktualisiert|HD asset + manifest updated|Asset HD aggiornato").into());
                }

                ui.horizontal(|ui| -> Result<()> {
                    if ui.button(lang.t("Exportieren (PNG)|Export (PNG)|Esporta (PNG)")).clicked() {
                        dialogs.save_file("hd_export", "asset.png", None);
                    }
                    if ui.button(lang.t("HD ersetzen + Manifest aktualisieren|Replace HD + update manifest|Sostituisci HD + manifest")).clicked() {
                        dialogs.open_file("hd_replace", &["png", "webp", "svg"], None);
                    }
                    Ok(())
                }).inner?;

                // Show HD + optional Classic side-by-side comparison
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.strong("HD");
                        let tex = ui.ctx().load_texture(
                            format!("hd_{rel}_{}_{}", state.tile_idx, raw.len()),
                            egui::ColorImage::from_rgba_unmultiplied([tile.width() as usize, tile.height() as usize], tile.as_raw()),
                            egui::TextureOptions::LINEAR,
                        );
                        if stadium{
                            ui.add(egui::Image::new(&tex).maintain_aspect_ratio(false).fit_to_exact_size(vec2(414.,243.)));
                        }else{
                            ui.add(egui::Image::new(&tex).max_size(vec2(420.0,320.0)));
                        }
                    });
                    if let (Some(classic_zip), Some(classic_rel)) = (active_classic_archive(game_root), classic_counterpart(&rel,state.tile_idx)) {
                        if let Ok(entries) = fs::read(&classic_zip).and_then(|b| read_zip_entries(&b).map_err(std::io::Error::other)) {
                            if let Some(c_bytes) = entries.get(&classic_rel) {
                                ui.separator();
                                ui.vertical(|ui| {
                                    ui.strong(format!("Classic ({classic_rel})"));
                                    if let Ok((c_img, pal)) = decode_indexed_png_palette(c_bytes) {
                                        let tex = ui.ctx().load_texture(
                                            format!("cl_{classic_rel}_{}", c_bytes.len()),
                                            egui::ColorImage::from_rgba_unmultiplied([c_img.width() as usize, c_img.height() as usize], c_img.as_raw()),
                                            egui::TextureOptions::NEAREST,
                                        );
                                        ui.add(egui::Image::new(&tex).max_size(vec2(320.0, 240.0)));
                                        if let Some(src) = take_dialog(completed, "classic_replace") {
                                            if let Ok(raw_src) = fs::read(&src) {
                                                if let Ok(repl) = decode_image(&src.display().to_string(), &raw_src) {
                                                    let fitted = fit_image(&repl, c_img.width(), c_img.height(), false);
                                                    if let Ok(indexed) = encode_classic_indexed_png(&fitted, &pal, None) {
                                                        if update_classic_archive_entry(&classic_zip, &classic_rel, indexed).is_ok() {
                                                            status = Some(lang.t("Classic-Asset mit Originalpalette gespeichert|Classic asset saved|Asset Classic salvato").into());
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        if ui.button(lang.t("Classic ersetzen (Palette erhalten)|Replace Classic (keep palette)|Sostituisci Classic")).clicked() {
                                            dialogs.open_file("classic_replace", &["png", "webp"], None);
                                        }
                                    }
                                });
                            }
                        }
                    }
                });
            }
            Ok(())
        }).inner?;
        Ok(())
    }).inner?;

    Ok(status)
}

fn collect_rel_assets(base: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_rel_assets(base, &p, out);
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            if matches!(ext.to_ascii_lowercase().as_str(), "webp" | "svg" | "png") {
                if let Ok(rel) = p.strip_prefix(base) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
}

fn atlas_grid(rel: &str) -> (u32, u32) {
    let f = rel.rsplit('/').next().unwrap_or(rel);
    if f.starts_with("stands-") || f == "boards.webp" {
        (1, 3)
    } else if f == "lamps.webp" {
        (3, 1)
    } else if f == "referee.webp" {
        (4, 1)
    } else if f == "special-dates.webp" {
        (2, 1)
    } else {
        (1, 1)
    }
}

fn classic_counterpart(hd_rel: &str,tile:usize) -> Option<String> {
    let f = hd_rel.rsplit('/').next().unwrap_or(hd_rel);
    if let Some(tier)=f.strip_prefix("stands-").and_then(|n|n.strip_suffix(".webp")).and_then(|n|n.parse::<usize>().ok()){
        return (tier<4 && (1..=3).contains(&tile)).then(||crate::stadium_editor::classic_stand(tier,tile-1))
    }
    let pic = match f {
        "training.svg" => "pictures/1.png",
        "arrows.svg" => "pictures/2.png",
        "office.webp" => "pictures/3.png",
        "title.webp" => "pictures/4.png",
        "camps.webp" => "pictures/5.png",
        "tactics.svg" => "pictures/6.png",
        "bank.svg" => "pictures/7.png",
        "referee.webp" => "pictures/8.png",
        "lamps.webp" => "pictures/40.png",
        "special-dates.webp" => "pictures/41.png",
        _ => return None,
    };
    Some(pic.into())
}
