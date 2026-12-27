//! Unified BMP 2.0 Data UI tabs: Packages, Clubs/Competitions/Presentation, Squads (with Age & Foot L/R/L+R),
//! Foreign Clubs, Kits & Coefficients.

use anyhow::Result;
use eframe::egui::{self, Color32, Frame, Margin, RichText, Stroke, Ui, vec2};
use serde_json::{Value, json};
use std::path::Path;

use crate::{
    assets_io::{read_package_crest, render_crest_like_game},
    i18n::Lang,
    packages::{
        Package, PackageSummary, age_from_birth_date, birth_date_for_age, market_value_to_skill,
        set_package_enabled, valid_bmp_text, valid_hex_rgb,
    },
    theme,
};

pub struct DataUiState {
    pub club: usize,
    pub player: usize,
    pub swap_club: usize,
    pub swap_target_club: usize,
    pub swap_target_player: usize,
    pub foreign_idx: usize,
    pub kit_idx: usize,
    pub coeff_idx: usize,
    pub filter: String,
    pub copy_id: String,
    pub copy_name: String,
    pub sub_tab_clubs: usize,   // 0=Clubs, 1=Competitions, 2=Presentation
    pub sub_tab_euro: usize,    // 0=Foreign, 1=Kits, 2=Coefficients
    pub crest_cache_key: (String, usize, usize),
    pub crest_tex: Option<egui::TextureHandle>,
    pub foreign_crest_cache_key: (String, usize, usize),
    pub foreign_crest_tex: Option<egui::TextureHandle>,
}

impl Default for DataUiState {
    fn default() -> Self {
        Self {
            club: 0,
            player: 0,
            swap_club: 0,
            swap_target_club: 0,
            swap_target_player: 1,
            foreign_idx: 0,
            kit_idx: 0,
            coeff_idx: 0,
            filter: String::new(),
            copy_id: String::new(),
            copy_name: String::new(),
            sub_tab_clubs: 0,
            sub_tab_euro: 0,
            crest_cache_key: (String::new(), usize::MAX, 0),
            crest_tex: None,
            foreign_crest_cache_key: (String::new(), usize::MAX, 0),
            foreign_crest_tex: None,
        }
    }
}

pub enum DataAction {
    None,
    OpenPackage(usize),
    ReloadPackages(String),
    GoToCrest(usize),
    CreateCopy { id: String, name: String },
}

pub fn packages_tab(
    ui: &mut Ui,
    lang: Lang,
    summaries: &[PackageSummary],
    active_idx: Option<usize>,
    pkg: Option<&Package>,
    state: &mut DataUiState,
) -> Result<DataAction> {
    let mut action = DataAction::None;
    let avail_h = (ui.available_height() - 4.0).max(320.0);

    ui.horizontal_top(|ui| -> Result<()> {
        // Left: clean flat package list inside one royal-navy HD panel
        ui.vertical(|ui| -> Result<()> {
            ui.set_width(310.0);
            theme::card_frame().show(ui, |ui| -> Result<()> {
                ui.vertical(|ui| -> Result<()> {
                    ui.set_width(284.0);
                    ui.set_min_height(avail_h - 24.0);
                    theme::section_heading(
                        ui,
                        lang.t("Datenpakete|Data packages|Pacchetti dati"),
                    );
                    theme::rule(ui);
                    egui::ScrollArea::vertical()
                        .id_salt("pkg_list")
                        .max_height((avail_h - 68.0).max(200.0))
                        .show(ui, |ui| {
                            for (i, s) in summaries.iter().enumerate() {
                                let selected = active_idx == Some(i);
                                let dot_col = if s.error.is_some() {
                                    theme::HD_RED
                                } else if s.enabled {
                                    theme::HD_GREEN
                                } else {
                                    theme::HD_MUTED
                                };
                                let row_fill = if selected {
                                    Color32::from_rgb(24, 52, 114)
                                } else if i % 2 == 0 {
                                    theme::NAVY_PANEL
                                } else {
                                    theme::NAVY_ROW_ALT
                                };
                                Frame::NONE
                                    .fill(row_fill)
                                    .stroke(if selected {
                                        Stroke::new(1.0, theme::HD_GOLD)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .inner_margin(Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        ui.vertical(|ui| {
                                            ui.set_width(264.0);
                                            ui.horizontal(|ui| {
                                                let (dot_rect, _) = ui.allocate_exact_size(vec2(10.0, 14.0), egui::Sense::hover());
                                                ui.painter().circle_filled(dot_rect.center(), 3.5, dot_col);
                                                if ui
                                                    .selectable_label(
                                                        selected,
                                                        RichText::new(&s.name)
                                                            .strong()
                                                            .color(if selected {
                                                                theme::HD_GOLD
                                                            } else {
                                                                theme::HD_WHITE
                                                            }),
                                                    )
                                                    .clicked()
                                                {
                                                    action = DataAction::OpenPackage(i);
                                                }
                                            });
                                            let meta = format!(
                                                "{}  ·  Format {}{}",
                                                s.id,
                                                s.version.map_or("?".into(), |v| v.to_string()),
                                                if s.has_careers { "  ·  Spielstände" } else { "" }
                                            );
                                            ui.label(
                                                RichText::new(meta)
                                                    .size(11.5)
                                                    .color(theme::HD_MUTED),
                                            );
                                            if let Some(err) = &s.error {
                                                ui.colored_label(theme::HD_RED, err);
                                            }
                                        });
                                    });
                            }
                        });
                    Ok(())
                })
                .inner
            })
            .inner
        })
        .inner?;

        ui.add_space(6.0);

        // Right: single clean full-width HD details & copy panel
        let right_w = (ui.available_width() - 4.0).max(380.0);
        ui.vertical(|ui| -> Result<()> {
            ui.set_width(right_w);
            theme::card_frame().show(ui, |ui| -> Result<()> {
                ui.vertical(|ui| -> Result<()> {
                    ui.set_width((right_w - 24.0).max(340.0));
                    ui.set_min_height(avail_h - 24.0);
                    if let Some(idx) = active_idx {
                        if let Some(s) = summaries.get(idx) {
                            ui.heading(&s.name);
                            let status_txt = if s.error.is_some() {
                                lang.t("Fehlerhaft|Invalid|Non valido")
                            } else if s.enabled {
                                lang.t("Aktiv|Enabled|Attivo")
                            } else {
                                lang.t("Deaktiviert|Disabled|Disattivato")
                            };
                            let status_col = if s.error.is_some() {
                                theme::HD_RED
                            } else if s.enabled {
                                theme::HD_GREEN
                            } else {
                                theme::HD_MUTED
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("ID: {}", s.id)).color(theme::HD_SKY));
                                ui.label(RichText::new("·").color(theme::HD_MUTED));
                                ui.label(
                                    RichText::new(format!(
                                        "Format {}",
                                        s.version.map_or("?".into(), |v| v.to_string())
                                    ))
                                    .color(theme::HD_MUTED),
                                );
                                if let Some(p) = pkg {
                                    ui.label(RichText::new("·").color(theme::HD_MUTED));
                                    ui.label(
                                        RichText::new(format!(
                                            "{} {}",
                                            p.entries.len(),
                                            lang.t("Dateien|files|file")
                                        ))
                                        .color(theme::HD_MUTED),
                                    );
                                }
                                ui.label(RichText::new("·").color(theme::HD_MUTED));
                                ui.label(RichText::new(status_txt).strong().color(status_col));
                            });
                            if s.disabled_by_manifest || s.disabled_by_file {
                                ui.label(
                                    RichText::new(format!(
                                        "manifest.enabled={} · .disabled={}",
                                        !s.disabled_by_manifest, s.disabled_by_file
                                    ))
                                    .size(11.5)
                                    .color(theme::HD_MUTED),
                                );
                            }
                            if s.has_careers {
                                ui.add_space(4.0);
                                ui.colored_label(
                                    theme::HD_GOLD,
                                    lang.t(
                                        "Hinweis: Vorhandene Spielstände in saves/<id> erkannt.|Note: Existing save games found in saves/<id>.|Nota: Salvataggi esistenti in saves/<id>.",
                                    ),
                                );
                            }
                            if let Some(err) = &s.error {
                                ui.colored_label(theme::HD_RED, err);
                            }
                            ui.add_space(8.0);
                            if s.error.is_none() {
                                let target_enable = !s.enabled;
                                let btn = if target_enable {
                                    lang.t("Paket aktivieren|Enable package|Attiva pacchetto")
                                } else {
                                    lang.t("Paket deaktivieren|Disable package|Disattiva pacchetto")
                                };
                                if ui.add(theme::primary_button(btn)).clicked() {
                                    set_package_enabled(&s.path, target_enable)?;
                                    action = DataAction::ReloadPackages(
                                        lang.t("Paketstatus aktualisiert|Package status updated|Stato aggiornato")
                                            .into(),
                                    );
                                }
                            }

                            if let Some(p) = pkg {
                                ui.add_space(10.0);
                                theme::rule(ui);
                                ui.add_space(4.0);
                                if p.original_version == 1 {
                                    ui.colored_label(
                                        theme::HD_SKY,
                                        lang.t(
                                            "Format 1 erkannt – wird beim Speichern automatisch nach Format 2 übernommen.|Format 1 detected – will be upgraded to Format 2 on save.|Formato 1 rilevato – salvato come Formato 2.",
                                        ),
                                    );
                                    ui.add_space(6.0);
                                }
                                theme::section_heading(
                                    ui,
                                    lang.t("Kopie mit neuer ID anlegen|Create copy with new ID|Crea copia con nuovo ID"),
                                );
                                ui.add_space(6.0);
                                egui::Grid::new("pkg_copy_grid")
                                    .num_columns(2)
                                    .spacing(vec2(12.0, 6.0))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("ID (a-z, 0-9, -)").color(theme::HD_MUTED));
                                        ui.add(egui::TextEdit::singleline(&mut state.copy_id).desired_width(260.0));
                                        ui.end_row();
                                        ui.label(
                                            RichText::new(lang.t("Anzeigename|Display name|Nome visualizzato"))
                                                .color(theme::HD_MUTED),
                                        );
                                        ui.add(egui::TextEdit::singleline(&mut state.copy_name).desired_width(260.0));
                                        ui.end_row();
                                    });
                                ui.add_space(8.0);
                                if ui
                                    .add(theme::primary_button(lang.t(
                                        "Als neues Paket speichern|Save as new package|Salva come nuovo pacchetto",
                                    )))
                                    .clicked()
                                {
                                    action = DataAction::CreateCopy {
                                        id: state.copy_id.trim().to_owned(),
                                        name: state.copy_name.trim().to_owned(),
                                    };
                                }
                            }
                        }
                    } else {
                        ui.label(
                            RichText::new(lang.t(
                                "Links ein Paket zum Bearbeiten auswählen.|Select a package on the left to edit.|Seleziona un pacchetto a sinistra.",
                            ))
                            .color(theme::HD_MUTED),
                        );
                    }
                    Ok(())
                })
                .inner
            })
            .inner
        })
        .inner?;
        Ok(())
    })
    .inner?;

    Ok(action)
}

pub fn clubs_and_leagues_tab(
    ui: &mut Ui,
    lang: Lang,
    game_root: &Path,
    pkg: &mut Package,
    state: &mut DataUiState,
) -> Result<DataAction> {
    let mut action = DataAction::None;
    let has_save = crate::packages::has_careers(game_root, pkg.id());
    if has_save && pkg.structural_change {
        ui.colored_label(
            Color32::from_rgb(190, 70, 0),
            lang.t(
                "Karriere vorhanden – Strukturänderung besser als Kopie speichern!|Existing career detected – save structural changes as a copy!|Carriera esistente – salva le modifiche strutturali come copia!",
            ),
        );
    }

    ui.horizontal(|ui| {
        if theme::nav_tab(ui, state.sub_tab_clubs == 0, lang.t("Vereine (64)|Clubs (64)|Club (64)")).clicked() {
            state.sub_tab_clubs = 0;
        }
        if theme::nav_tab(ui, state.sub_tab_clubs == 1, lang.t("Ligen & Pokal|Leagues & Cup|Leghe e Coppa")).clicked() {
            state.sub_tab_clubs = 1;
        }
        if theme::nav_tab(ui, state.sub_tab_clubs == 2, lang.t("Präsentation|Presentation|Presentazione")).clicked() {
            state.sub_tab_clubs = 2;
        }
    });
    ui.add_space(6.0);

    match state.sub_tab_clubs {
        0 => {
            let mut clubs = pkg.json("clubs.json")?;
            let mut squads = pkg.json("squads.json")?;
            let comp = pkg.json("competitions.json")?;
            let kits_json = pkg.json("kits.json").ok();
            let t0 = comp["leagues"][0]["teamCount"].as_u64().unwrap_or(18) as usize;
            let t1 = comp["leagues"][1]["teamCount"].as_u64().unwrap_or(18) as usize;
            let t2 = comp["leagues"][2]["teamCount"].as_u64().unwrap_or(20) as usize;
            let before_clubs = clubs.clone();
            let before_squads = squads.clone();
            let avail_h = (ui.available_height() - 4.0).max(400.0);

            ui.horizontal_top(|ui| {
                // Left sidebar: clean full-height BMP 2.0 HD club list (no noisy badges)
                ui.vertical(|ui| {
                    ui.set_width(248.0);
                    theme::card_frame().show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(222.0);
                            ui.set_min_height(avail_h - 24.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut state.filter)
                                    .desired_width(218.0)
                                    .hint_text(lang.t("Verein suchen ...|Search club ...|Cerca club ...")),
                            );
                            ui.add_space(4.0);
                            let q = state.filter.to_uppercase();
                            egui::ScrollArea::vertical()
                                .id_salt("clubs_64")
                                .max_height((avail_h - 60.0).max(200.0))
                                .show(ui, |ui| {
                                    if let Some(arr) = clubs.as_array() {
                                        for (i, c) in arr.iter().enumerate() {
                                            let name = c["name"].as_str().unwrap_or("?");
                                            if !q.is_empty() && !name.to_uppercase().contains(&q) {
                                                continue;
                                            }
                                            let section = if i == 0 {
                                                Some((comp["leagues"][0]["name"].as_str().unwrap_or("Liga 1"), theme::HD_GOLD))
                                            } else if i == t0 {
                                                Some((comp["leagues"][1]["name"].as_str().unwrap_or("Liga 2"), theme::HD_SKY))
                                            } else if i == t0 + t1 {
                                                Some((comp["leagues"][2]["name"].as_str().unwrap_or("Liga 3"), theme::HD_GREEN))
                                            } else if i == t0 + t1 + t2 {
                                                Some((comp["pool"]["name"].as_str().unwrap_or("Pool"), theme::HD_MUTED))
                                            } else {
                                                None
                                            };
                                            if let Some((title, col)) = section {
                                                if i > 0 {
                                                    ui.add_space(6.0);
                                                }
                                                ui.label(
                                                    RichText::new(title.to_uppercase())
                                                        .size(11.0)
                                                        .strong()
                                                        .color(col),
                                                );
                                                theme::rule(ui);
                                            }
                                            let selected = state.club == i;
                                            if ui
                                                .selectable_label(
                                                    selected,
                                                    RichText::new(format!("{i:02}  {name}")).color(if selected {
                                                        theme::HD_GOLD
                                                    } else {
                                                        theme::HD_WHITE
                                                    }),
                                                )
                                                .clicked()
                                            {
                                                state.club = i;
                                            }
                                        }
                                    }
                                });
                        });
                    });
                });

                ui.add_space(6.0);

                // Right pane: ONE unified full-width, full-height BMP 2.0 HD royal-navy panel!
                let right_w = (ui.available_width() - 4.0).max(520.0);
                ui.vertical(|ui| {
                    ui.set_width(right_w);
                    let i = state.club.min(63);

                    let wappen_len = pkg
                        .entries
                        .get(pkg.manifest["crests"].as_str().unwrap_or("Wappen.zip"))
                        .map_or(0, Vec::len);
                    let cache_key = (pkg.id().to_owned(), i, wappen_len);
                    if state.crest_cache_key != cache_key {
                        state.crest_cache_key = cache_key;
                        state.crest_tex = read_package_crest(pkg, i).ok().and_then(|(name, bytes)| {
                            let img = render_crest_like_game(&name, &bytes, 152).ok()?;
                            Some(ui.ctx().load_texture(
                                format!("club_hero_crest_{}_{i}_{wappen_len}", pkg.id()),
                                egui::ColorImage::from_rgba_unmultiplied(
                                    [img.width() as usize, img.height() as usize],
                                    img.as_raw(),
                                ),
                                egui::TextureOptions::LINEAR,
                            ))
                        });
                    }

                    let (avg_age, avg_skill, total_val) = squads
                        .as_array()
                        .and_then(|a| a.get(i))
                        .and_then(|s| s["players"].as_array())
                        .map(|pl| {
                            let n = pl.len().max(1) as f32;
                            let mut sum_age = 0.0f32;
                            let mut sum_sk = 0.0f32;
                            let mut sum_mv = 0u64;
                            for p in pl {
                                let age = p["age"]
                                    .as_u64()
                                    .map(|v| v as u8)
                                    .or_else(|| {
                                        p["birth_date"].as_str().and_then(age_from_birth_date)
                                    })
                                    .unwrap_or(24);
                                let mv = p["market_value_eur"].as_u64().unwrap_or(1_000_000);
                                sum_age += age as f32;
                                sum_sk += market_value_to_skill(mv.min(u32::MAX as u64) as u32) as f32;
                                sum_mv += mv;
                            }
                            (sum_age / n, sum_sk / n, sum_mv)
                        })
                        .unwrap_or((0.0, 0.0, 0));

                    let league_label = if i < t0 {
                        comp["leagues"][0]["name"].as_str().unwrap_or("Liga 1")
                    } else if i < t0 + t1 {
                        comp["leagues"][1]["name"].as_str().unwrap_or("Liga 2")
                    } else if i < t0 + t1 + t2 {
                        comp["leagues"][2]["name"].as_str().unwrap_or("Liga 3")
                    } else {
                        comp["pool"]["name"].as_str().unwrap_or("Pool")
                    };

                    let mut do_swap_club: Option<usize> = None;
                    theme::card_frame().show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width((right_w - 24.0).max(480.0));
                            ui.set_min_height(avail_h - 24.0);

                            if let Some(c) = clubs.as_array_mut().and_then(|a| a.get_mut(i)) {
                                // Club Header (In-game framed crest + clean tabular club metadata, zero KPI boxes!)
                                ui.horizontal_top(|ui| {
                                    let crest_resp = theme::hd_crest_frame(
                                        ui,
                                        state.crest_tex.as_ref(),
                                        76.0,
                                        false,
                                        true,
                                    );
                                    if crest_resp
                                        .on_hover_text(lang.t(
                                            "Klicken, um Wappen zu bearbeiten|Click to edit crest|Clicca per modificare lo stemma",
                                        ))
                                        .clicked()
                                    {
                                        action = DataAction::GoToCrest(i);
                                    }

                                    ui.add_space(10.0);

                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.heading(c["name"].as_str().unwrap_or("?"));
                                            ui.label(
                                                RichText::new(format!("#{i:02} · {league_label}"))
                                                    .color(theme::HD_MUTED),
                                            );
                                            if let Some(kit) = kits_json
                                                .as_ref()
                                                .and_then(|k| k.as_array())
                                                .and_then(|a| a.get(i))
                                            {
                                                for kfield in ["home", "away"] {
                                                    if let Some(hex) = kit[kfield]["shirt"].as_str() {
                                                        if let Some(col) = parse_hex_color(hex) {
                                                            let (r, _) = ui.allocate_exact_size(
                                                                vec2(13.0, 13.0),
                                                                egui::Sense::hover(),
                                                            );
                                                            ui.painter().rect_filled(r, 1.0, col);
                                                            ui.painter().rect_stroke(
                                                                r,
                                                                1.0,
                                                                Stroke::new(1.0, theme::STONE_HI),
                                                                egui::StrokeKind::Inside,
                                                            );
                                                        }
                                                    }
                                                }
                                            }
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if ui
                                                    .add(theme::gold_button(lang.t(
                                                        "Wappen bearbeiten|Edit crest|Modifica stemma",
                                                    )))
                                                    .clicked()
                                                {
                                                    action = DataAction::GoToCrest(i);
                                                }
                                            });
                                        });

                                        // Single calm stats line
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(RichText::new(lang.t("Ø Stärke|Avg skill|Media forza")).color(theme::HD_MUTED));
                                            ui.label(RichText::new(format!("{avg_skill:.1}")).strong().color(theme::HD_GREEN));
                                            ui.label(RichText::new("·").color(theme::HD_MUTED));
                                            ui.label(RichText::new(lang.t("Ø Alter|Avg age|Età media")).color(theme::HD_MUTED));
                                            ui.label(RichText::new(format!("{avg_age:.1}")).strong().color(theme::HD_SKY));
                                            ui.label(RichText::new("·").color(theme::HD_MUTED));
                                            ui.label(RichText::new(lang.t("Kaderwert|Squad value|Valore rosa")).color(theme::HD_MUTED));
                                            ui.label(
                                                RichText::new(format!("{:.1} Mio €", total_val as f64 / 1_000_000.0))
                                                    .strong()
                                                    .color(theme::HD_GOLD),
                                            );
                                        });

                                        ui.add_space(4.0);

                                        // Compact club edit row
                                        let mut name = c["name"].as_str().unwrap_or("").to_owned();
                                        let mut stad_name = c["stadium"]["name"].as_str().unwrap_or("").to_owned();
                                        let mut cap = c["stadium"]["capacity"].as_u64().unwrap_or(15000) as u32;
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(RichText::new(lang.t("Verein|Club|Club")).color(theme::HD_MUTED));
                                            if ui
                                                .add(egui::TextEdit::singleline(&mut name).desired_width(185.0))
                                                .changed()
                                                && valid_bmp_text(&name, 22)
                                            {
                                                c["name"] = json!(name);
                                                pkg.structural_change = true;
                                            }
                                            ui.label(RichText::new(lang.t("Stadion|Stadium|Stadio")).color(theme::HD_MUTED));
                                            if ui
                                                .add(egui::TextEdit::singleline(&mut stad_name).desired_width(185.0))
                                                .changed()
                                            {
                                                c["stadium"]["name"] = json!(stad_name);
                                            }
                                            ui.label(RichText::new(lang.t("Plätze|Capacity|Posti")).color(theme::HD_MUTED));
                                            if ui
                                                .add(egui::DragValue::new(&mut cap).range(1000..=150000).speed(500))
                                                .changed()
                                            {
                                                c["stadium"]["capacity"] = json!(cap);
                                            }
                                        });

                                        // Previous season + swap
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new(lang.t("Vorsaison:|Prev. season:|Stagione prec.:"))
                                                    .size(12.0)
                                                    .color(theme::HD_MUTED),
                                            );
                                            for (key, lbl) in [
                                                ("wins", "S|W|V"),
                                                ("draws", "U|D|N"),
                                                ("losses", "N|L|P"),
                                                ("goals_for", "T+|GF|GF"),
                                                ("goals_against", "T-|GA|GS"),
                                                ("rank", "Rang|Rank|Pos"),
                                            ] {
                                                let mut v = c["previousTable"][key].as_u64().unwrap_or(0) as u32;
                                                ui.label(RichText::new(lang.t(lbl)).size(12.0).color(theme::HD_MUTED));
                                                if ui.add(egui::DragValue::new(&mut v).range(0..=255)).changed() {
                                                    c["previousTable"][key] = json!(v);
                                                }
                                            }
                                            ui.separator();
                                            ui.label(RichText::new(lang.t("Tausch #|Swap #|Scambia #")).size(12.0).color(theme::HD_MUTED));
                                            ui.add(egui::DragValue::new(&mut state.swap_club).range(0..=63));
                                            if ui.button(lang.t("Tauschen|Swap|Scambia")).clicked()
                                                && state.swap_club != i
                                            {
                                                do_swap_club = Some(state.swap_club);
                                            }
                                        });
                                    });
                                });

                                ui.add_space(6.0);
                                theme::rule(ui);
                                ui.add_space(2.0);

                                // Squad Table (IHRE MANNSCHAFT style — full remaining height, wide unclipped names!)
                                theme::section_heading(
                                    ui,
                                    lang.t("Kader (20 Spieler)|Squad (20 Players)|Rosa (20 Giocatori)"),
                                );
                                ui.add_space(4.0);

                                let table_h = (ui.available_height() - 4.0).max(260.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("club_inline_squad_table")
                                    .max_height(table_h)
                                    .show(ui, |ui| {
                                        if let Some(players) = squads
                                            .as_array_mut()
                                            .and_then(|a| a.get_mut(i))
                                            .and_then(|s| s["players"].as_array_mut())
                                        {
                                            let mut swap_pair: Option<(usize, usize)> = None;
                                            egui::Grid::new("inline_squad_grid")
                                                .num_columns(8)
                                                .striped(true)
                                                .spacing(vec2(12.0, 4.0))
                                                .show(ui, |ui| {
                                                    for h in [
                                                        "#",
                                                        lang.t("Pos|Pos|Ruolo"),
                                                        lang.t("Spielername|Player Name|Giocatore"),
                                                        lang.t("Alter|Age|Età"),
                                                        lang.t("Marktwert (€)|Market Value (€)|Valore (€)"),
                                                        lang.t("Stärke|Skill|Forza"),
                                                        lang.t("Fuß|Foot|Piede"),
                                                        "",
                                                    ] {
                                                        ui.label(
                                                            RichText::new(h)
                                                                .size(12.0)
                                                                .strong()
                                                                .color(theme::HD_SKY),
                                                        );
                                                    }
                                                    ui.end_row();

                                                    let len = players.len();
                                                    for (pi, p) in players.iter_mut().enumerate() {
                                                        ui.label(
                                                            RichText::new(format!("{:02}", pi + 1))
                                                                .monospace()
                                                                .color(theme::HD_MUTED),
                                                        );

                                                        let cur_pos = p["position"]
                                                            .as_str()
                                                            .unwrap_or(if pi < 2 {
                                                                "TW"
                                                            } else if pi < 8 {
                                                                "AB"
                                                            } else if pi < 15 {
                                                                "MF"
                                                            } else {
                                                                "ST"
                                                            })
                                                            .to_owned();
                                                        let pos_col = match cur_pos.as_str() {
                                                            "TW" | "GK" => theme::HD_GOLD,
                                                            "AB" | "DF" => theme::HD_SKY,
                                                            "MF" => theme::HD_GREEN,
                                                            _ => theme::HD_RED,
                                                        };
                                                        egui::ComboBox::from_id_salt(("inline_pos", i, pi))
                                                            .width(50.0)
                                                            .selected_text(RichText::new(&cur_pos).strong().color(pos_col))
                                                            .show_ui(ui, |ui| {
                                                                for opt in ["TW", "AB", "MF", "ST"] {
                                                                    if ui.selectable_label(cur_pos == opt, opt).clicked() {
                                                                        p["position"] = json!(opt);
                                                                    }
                                                                }
                                                            });

                                                        // Wide player name field (add_sized prevents egui::Grid from shrinking it!)
                                                        let mut pname = p["name"].as_str().unwrap_or("").to_owned();
                                                        if ui
                                                            .add_sized(
                                                                vec2(195.0, 20.0),
                                                                egui::TextEdit::singleline(&mut pname),
                                                            )
                                                            .changed()
                                                            && valid_bmp_text(&pname, 20)
                                                        {
                                                            p["name"] = json!(pname);
                                                        }

                                                        // Fixed Age (synced with birth_date)
                                                        let mut age = p["age"]
                                                            .as_u64()
                                                            .map(|v| v as u8)
                                                            .or_else(|| {
                                                                p["birth_date"]
                                                                    .as_str()
                                                                    .and_then(age_from_birth_date)
                                                            })
                                                            .unwrap_or(24);
                                                        if ui
                                                            .add(
                                                                egui::DragValue::new(&mut age)
                                                                    .range(15..=45)
                                                                    .speed(0.2),
                                                            )
                                                            .changed()
                                                        {
                                                            let existing_bd = p["birth_date"].as_str().map(str::to_owned);
                                                            p["age"] = json!(age);
                                                            p["birth_date"] = json!(birth_date_for_age(age, existing_bd.as_deref()));
                                                        }

                                                        // Market Value (€)
                                                        let mut mv = p["market_value_eur"]
                                                            .as_u64()
                                                            .unwrap_or(1_000_000)
                                                            as u32;
                                                        if ui
                                                            .add(
                                                                egui::DragValue::new(&mut mv)
                                                                    .range(25_000..=250_000_000)
                                                                    .speed(50_000.0),
                                                            )
                                                            .changed()
                                                        {
                                                            p["market_value_eur"] = json!(mv);
                                                        }

                                                        // Derived Skill bar
                                                        let sk = market_value_to_skill(mv);
                                                        theme::skill_bar(ui, sk);

                                                        // Fixed Foot (Zufall / L / R / L+R)
                                                        let foot_str = p["foot"].as_str().unwrap_or("").to_owned();
                                                        let foot_lbl = match foot_str.as_str() {
                                                            "L" => "L",
                                                            "R" => "R",
                                                            "L+R" => "L+R",
                                                            _ => lang.t("Zufall|Random|Casuale"),
                                                        };
                                                        egui::ComboBox::from_id_salt(("inline_foot", i, pi))
                                                            .width(68.0)
                                                            .selected_text(foot_lbl)
                                                            .show_ui(ui, |ui| {
                                                                if ui.selectable_label(foot_str.is_empty(), lang.t("Zufall|Random|Casuale")).clicked() {
                                                                    if let Some(o) = p.as_object_mut() {
                                                                        o.remove("foot");
                                                                    }
                                                                }
                                                                for fopt in ["L", "R", "L+R"] {
                                                                    if ui.selectable_label(foot_str == fopt, fopt).clicked() {
                                                                        p["foot"] = json!(fopt);
                                                                    }
                                                                }
                                                            });

                                                        // Reorder buttons (crisp ASCII - zero missing Unicode glyph boxes!)
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 3.0;
                                                            if ui.add_enabled(pi > 0, egui::Button::new("^").small()).clicked() {
                                                                swap_pair = Some((pi, pi - 1));
                                                            }
                                                            if ui.add_enabled(pi + 1 < len, egui::Button::new("v").small()).clicked() {
                                                                swap_pair = Some((pi, pi + 1));
                                                            }
                                                        });

                                                        ui.end_row();
                                                    }
                                                });
                                            if let Some((a, b)) = swap_pair {
                                                players.swap(a, b);
                                            }
                                        }
                                    });
                            }
                        });
                    });
                    if let Some(j) = do_swap_club {
                        if let Some(arr) = clubs.as_array_mut() {
                            arr.swap(i, j);
                            arr[i]["slot"] = json!(i);
                            arr[i]["crest"] = json!(80 + i);
                            arr[j]["slot"] = json!(j);
                            arr[j]["crest"] = json!(80 + j);
                        }
                        if let Some(sa) = squads.as_array_mut() {
                            sa.swap(i, j);
                            sa[i]["slot"] = json!(i);
                            sa[j]["slot"] = json!(j);
                        }
                        if let Ok(mut kits) = pkg.json("kits.json") {
                            if let Some(ka) = kits.as_array_mut() {
                                ka.swap(i, j);
                                ka[i]["slot"] = json!(i);
                                ka[j]["slot"] = json!(j);
                            }
                            let _ = pkg.set_json("kits.json", &kits);
                        }
                        pkg.structural_change = true;
                        state.club = j;
                    }
                });
            });

            if clubs != before_clubs {
                pkg.set_json("clubs.json", &clubs)?;
            }
            if squads != before_squads {
                pkg.set_json("squads.json", &squads)?;
            }
        }
        1 => {
            let mut comp = pkg.json("competitions.json")?;
            let before = comp.clone();
            let avail_w = (ui.available_width() - 4.0).max(520.0);
            let avail_h = (ui.available_height() - 4.0).max(400.0);
            theme::card_frame().show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width((avail_w - 24.0).max(480.0));
                    ui.set_min_height(avail_h - 24.0);
                    theme::section_heading(ui, lang.t("Ligen & Pokal|Leagues & Cup|Leghe e Coppa"));
                    theme::rule(ui);
                    ui.horizontal(|ui| {
                        let mut country = comp["country"].as_str().unwrap_or("DE").to_owned();
                        let mut assoc = comp["association"].as_str().unwrap_or("GER").to_owned();
                        ui.label(RichText::new("Land (ISO 2)").color(theme::HD_MUTED));
                        if ui.add(egui::TextEdit::singleline(&mut country).desired_width(60.0)).changed() {
                            comp["country"] = json!(country.to_uppercase());
                        }
                        ui.label(RichText::new("Verband (3)").color(theme::HD_MUTED));
                        if ui.add(egui::TextEdit::singleline(&mut assoc).desired_width(70.0)).changed() {
                            comp["association"] = json!(assoc.to_uppercase());
                        }
                    });
                    theme::rule(ui);
                    if let Some(leagues) = comp["leagues"].as_array_mut() {
                        for (idx, lg) in leagues.iter_mut().enumerate() {
                            ui.label(RichText::new(format!("Liga {}", idx + 1)).strong().color(theme::HD_SKY));
                            ui.horizontal_wrapped(|ui| {
                                let mut name = lg["name"].as_str().unwrap_or("").to_owned();
                                let mut short = lg["shortName"].as_str().unwrap_or("").to_owned();
                                let mut tc = lg["teamCount"].as_u64().unwrap_or(18) as usize;
                                let mut dr = lg["directRelegation"].as_u64().unwrap_or(2) as u64;
                                let mut po = lg["relegationPlayoff"].as_bool().unwrap_or(false);
                                ui.label("Name");
                                if ui.add(egui::TextEdit::singleline(&mut name).desired_width(180.0)).changed() { lg["name"] = json!(name); }
                                ui.label("Kurz");
                                if ui.add(egui::TextEdit::singleline(&mut short).desired_width(110.0)).changed() { lg["shortName"] = json!(short); }
                                egui::ComboBox::from_id_salt(("tc", idx)).width(54.0).selected_text(format!("{tc}")).show_ui(ui, |ui| {
                                    if ui.selectable_value(&mut tc, 18, "18").changed() { lg["teamCount"] = json!(18); pkg.structural_change = true; }
                                    if ui.selectable_value(&mut tc, 20, "20").changed() { lg["teamCount"] = json!(20); pkg.structural_change = true; }
                                });
                                ui.label(lang.t("Absteiger|Relegation|Retrocessioni"));
                                if ui.add(egui::DragValue::new(&mut dr).range(0..=4)).changed() {
                                    lg["directRelegation"] = json!(dr);
                                    pkg.structural_change = true;
                                }
                                if idx < 2 && ui.checkbox(&mut po, "Relegation").changed() {
                                    lg["relegationPlayoff"] = json!(po);
                                    pkg.structural_change = true;
                                }
                            });
                            ui.add_space(4.0);
                        }
                    }
                    theme::rule(ui);
                    ui.label(RichText::new(lang.t("Nationaler Pokal|National Cup|Coppa Nazionale")).strong().color(theme::HD_SKY));
                    ui.horizontal(|ui| {
                        let mut cn = comp["nationalCup"]["name"].as_str().unwrap_or("").to_owned();
                        let mut cs = comp["nationalCup"]["shortName"].as_str().unwrap_or("").to_owned();
                        ui.label("Name");
                        if ui.add(egui::TextEdit::singleline(&mut cn).desired_width(180.0)).changed() { comp["nationalCup"]["name"] = json!(cn); }
                        ui.label("Kurz");
                        if ui.add(egui::TextEdit::singleline(&mut cs).desired_width(110.0)).changed() { comp["nationalCup"]["shortName"] = json!(cs); }
                    });
                });
            });
            if comp != before {
                pkg.set_json("competitions.json", &comp)?;
            }
        }
        _ => {
            let pres_key = pkg.manifest["presentation"]
                .as_str()
                .unwrap_or("presentation/pre-match.json")
                .to_owned();
            let mut pres = pkg.json(&pres_key)?;
            let before = pres.clone();
            let mut offset = pres["leagueTitleOffsetY"].as_i64().unwrap_or(0);
            if ui.add(egui::Slider::new(&mut offset, -100..=100)
                .text(lang.t("Ligatitel Y-Versatz|League title Y offset|Offset Y titolo campionato"))).changed() {
                pres["leagueTitleOffsetY"] = json!(offset);
            }
            if pres["flagSvg"].is_string() {
                ui.label("presentation/flag.svg");
                let mut extend = pres["flagExtendEdges"].as_bool().unwrap_or(false);
                if ui.checkbox(&mut extend, lang.t("16:9 nur Seiten erweitern|16:9 extend edges only|16:9 estendi solo i lati")).changed() {
                    pres["flagExtendEdges"] = json!(extend);
                }
            } else {
                ui.strong(lang.t("Flaggenstreifen (RGB)|Flag stripes (RGB)|Strisce bandiera (RGB)"));
                ui.horizontal(|ui| {
                    if let Some(stripes) = pres["stripes"].as_array_mut() {
                        for s in stripes.iter_mut() {
                            let mut rgb = rgb_from_val(s);
                            if ui.color_edit_button_srgb(&mut rgb).changed() {
                                *s = json!([rgb[0], rgb[1], rgb[2]]);
                            }
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                for (key, lbl) in [
                    ("leagueBackground", "Liga-Hintergrund|League background|Sfondo campionato"),
                    ("leagueGlow", "Liga-Licht|League glow|Luce campionato"),
                    ("leagueAccent", "Liga-Akzent|League accent|Accento lega"),
                    ("cupBackground", "Pokal-Hintergrund|Cup background|Sfondo coppa"),
                    ("cupGlow", "Pokal-Licht|Cup glow|Luce coppa"),
                    ("cupAccent", "Pokal-Akzent|Cup accent|Accento coppa"),
                ] {
                    ui.label(lang.t(lbl));
                    let mut rgb = match key {
                        "leagueBackground" if pres[key].is_null() => [16,19,30],
                        "leagueGlow" if pres[key].is_null() => [160,126,78],
                        _ => rgb_from_val(&pres[key]),
                    };
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        pres[key] = json!([rgb[0], rgb[1], rgb[2]]);
                    }
                }
            });
            if pres != before {
                pkg.set_json(&pres_key, &pres)?;
            }
        }
    }

    Ok(action)
}

pub fn squads_tab(ui: &mut Ui, lang: Lang, pkg: &mut Package, state: &mut DataUiState) -> Result<()> {
    let clubs = pkg.json("clubs.json")?;
    let mut squads = pkg.json("squads.json")?;
    let before = squads.clone();
    let avail_h = (ui.available_height() - 4.0).max(400.0);

    ui.horizontal_top(|ui| {
        // Club list
        ui.vertical(|ui| {
            ui.set_width(230.0);
            theme::card_frame().show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(204.0);
                    ui.set_min_height(avail_h - 24.0);
                    theme::section_heading(ui, lang.t("Vereine|Clubs|Club"));
                    theme::rule(ui);
                    egui::ScrollArea::vertical().id_salt("sq_clubs").max_height((avail_h - 68.0).max(200.0)).show(ui, |ui| {
                        if let Some(arr) = clubs.as_array() {
                            for (i, c) in arr.iter().enumerate() {
                                let lbl = format!("{i:02} {}", c["name"].as_str().unwrap_or("?"));
                                if ui.selectable_value(&mut state.club, i, lbl).clicked() {
                                    state.player = 0;
                                }
                            }
                        }
                    });
                });
            });
        });
        ui.add_space(6.0);

        // Players of selected club
        let ci = state.club.min(63);
        ui.vertical(|ui| {
            ui.set_width(250.0);
            theme::card_frame().show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(224.0);
                    ui.set_min_height(avail_h - 24.0);
                    theme::section_heading(ui, lang.t("Kader|Squad|Rosa"));
                    theme::rule(ui);
                    if let Some(players) = squads[ci]["players"].as_array() {
                        egui::ScrollArea::vertical().id_salt("sq_players").max_height((avail_h - 68.0).max(200.0)).show(ui, |ui| {
                            for (k, p) in players.iter().enumerate() {
                                let pos = p["position"].as_str().unwrap_or("?");
                                let name = p["name"].as_str().unwrap_or("?");
                                let foot = p["foot"].as_str().unwrap_or("");
                                let suffix = if foot.is_empty() { String::new() } else { format!(" [{foot}]") };
                                ui.selectable_value(&mut state.player, k, format!("{:02} {pos}  {name}{suffix}", k + 1));
                            }
                        });
                    }
                });
            });
        });
        ui.add_space(6.0);

        // Selected player editor (full remaining width & height!)
        let right_w = (ui.available_width() - 4.0).max(380.0);
        ui.vertical(|ui| {
            ui.set_width(right_w);
            theme::card_frame().show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width((right_w - 24.0).max(340.0));
                    ui.set_min_height(avail_h - 24.0);
                    let pi = state.player.min(19);
                    if let Some(p) = squads[ci]["players"].as_array_mut().and_then(|a| a.get_mut(pi)) {
                        ui.heading(format!("#{:02} · {}", pi + 1, p["name"].as_str().unwrap_or("?")));
                        theme::rule(ui);
                        let mut name = p["name"].as_str().unwrap_or("").to_owned();
                        ui.horizontal(|ui| {
                            ui.label("Name");
                            if ui.add(egui::TextEdit::singleline(&mut name).desired_width(220.0)).changed() && valid_bmp_text(&name, 25) {
                                p["name"] = json!(name);
                            }
                            let mut pos = p["position"].as_str().unwrap_or("MF").to_owned();
                            egui::ComboBox::from_id_salt("pl_pos").width(64.0).selected_text(&pos).show_ui(ui, |ui| {
                                for code in ["TW", "AB", "MF", "ST"] {
                                    if ui.selectable_value(&mut pos, code.into(), code).changed() {
                                        p["position"] = json!(code);
                                    }
                                }
                            });
                        });

                        let cur_bd = p["birth_date"].as_str().unwrap_or("2000-06-15").to_owned();
                        let mut age = p["age"]
                            .as_u64()
                            .and_then(|v| u8::try_from(v).ok())
                            .or_else(|| age_from_birth_date(&cur_bd))
                            .unwrap_or(25);
                        ui.horizontal(|ui| {
                            ui.label(lang.t("Alter|Age|Età"));
                            if ui.add(egui::DragValue::new(&mut age).range(16..=45)).changed() {
                                let new_bd = birth_date_for_age(age, Some(&cur_bd));
                                p["birth_date"] = json!(new_bd);
                                p["age"] = json!(age);
                            }
                            ui.label(lang.t("Geburtsdatum|Birth date|Data di nascita"));
                            let mut bd = cur_bd.clone();
                            if ui.add(egui::TextEdit::singleline(&mut bd).desired_width(110.0)).changed() {
                                p["birth_date"] = json!(bd);
                            }
                        });

                        let mut mv = p["market_value_eur"].as_u64().unwrap_or(0) as u32;
                        ui.horizontal(|ui| {
                            ui.label(lang.t("Marktwert|Market value|Valore di mercato"));
                            if ui.add(egui::DragValue::new(&mut mv).range(0..=500_000_000).speed(50_000).suffix(" €")).changed() {
                                p["market_value_eur"] = json!(mv);
                            }
                            theme::skill_bar(ui, market_value_to_skill(mv));
                        });

                        let mut foot = p["foot"].as_str().unwrap_or("").to_owned();
                        ui.horizontal(|ui| {
                            ui.label(lang.t("Spielfuß|Foot|Piede"));
                            for (val, lbl) in [
                                ("", lang.t("Zufall|Random|Casuale")),
                                ("L", "L"),
                                ("R", "R"),
                                ("L+R", "L+R"),
                            ] {
                                if theme::nav_tab(ui, foot == val, lbl).clicked() {
                                    foot = val.to_owned();
                                    if val.is_empty() {
                                        if let Some(obj) = p.as_object_mut() {
                                            obj.remove("foot");
                                        }
                                    } else {
                                        p["foot"] = json!(val);
                                    }
                                }
                            }
                        });

                        ui.add_space(6.0);
                        theme::rule(ui);
                        ui.horizontal(|ui| {
                            ui.label(lang.t("Tauschen mit Verein / Platz|Swap with club / slot|Scambia con club / posto"));
                            ui.add(egui::DragValue::new(&mut state.swap_target_club).range(0..=63).prefix("#"));
                            ui.add(egui::DragValue::new(&mut state.swap_target_player).range(1..=20));
                            if ui.button(lang.t("Tauschen|Swap|Scambia")).clicked() {
                                let tc = state.swap_target_club;
                                let tp = state.swap_target_player.saturating_sub(1);
                                if let (Some(a), Some(b)) = (
                                    squads[ci]["players"].as_array().and_then(|v| v.get(pi)).cloned(),
                                    squads[tc]["players"].as_array().and_then(|v| v.get(tp)).cloned(),
                                ) {
                                    squads[ci]["players"][pi] = b;
                                    squads[tc]["players"][tp] = a;
                                }
                            }
                        });
                    }
                });
            });
        });
    });

    if squads != before {
        pkg.set_json("squads.json", &squads)?;
    }
    Ok(())
}

pub fn europe_and_kits_tab(
    ui: &mut Ui,
    lang: Lang,
    pkg: &mut Package,
    state: &mut DataUiState,
) -> Result<DataAction> {
    let mut action = DataAction::None;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut state.sub_tab_euro, 0, lang.t("International (136)|Foreign (136)|Estero (136)"));
        ui.selectable_value(&mut state.sub_tab_euro, 1, lang.t("Trikots (200)|Kits (200)|Divise (200)"));
        ui.selectable_value(&mut state.sub_tab_euro, 2, lang.t("Verbände (40)|Associations (40)|Federazioni (40)"));
    });
    ui.separator();

    match state.sub_tab_euro {
        0 => {
            let mut foreign = pkg.json("foreign.json")?;
            let coeffs = pkg.json("coefficients.json")?;
            let before = foreign.clone();
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(250.0);
                    egui::ScrollArea::vertical().id_salt("for_list").max_height(500.0).show(ui, |ui| {
                        if let Some(arr) = foreign.as_array() {
                            for (i, f) in arr.iter().enumerate() {
                                let lbl = format!("{:03} {} ({})", 64 + i, f["name"].as_str().unwrap_or("?"), f["competition"].as_str().unwrap_or(""));
                                ui.selectable_value(&mut state.foreign_idx, i, lbl);
                            }
                        }
                    });
                });
                ui.separator();
                ui.vertical(|ui| {
                    let i = state.foreign_idx.min(135);
                    let slot = 64 + i;
                    let wappen_len = pkg
                        .entries
                        .get(pkg.manifest["crests"].as_str().unwrap_or("Wappen.zip"))
                        .map_or(0, Vec::len);
                    let fkey = (pkg.id().to_owned(), slot, wappen_len);
                    if state.foreign_crest_cache_key != fkey {
                        state.foreign_crest_cache_key = fkey;
                        state.foreign_crest_tex = read_package_crest(pkg, slot).ok().and_then(|(name, bytes)| {
                            let img = render_crest_like_game(&name, &bytes, 152).ok()?;
                            Some(ui.ctx().load_texture(
                                format!("for_crest_{}_{slot}_{wappen_len}", pkg.id()),
                                egui::ColorImage::from_rgba_unmultiplied(
                                    [img.width() as usize, img.height() as usize],
                                    img.as_raw(),
                                ),
                                egui::TextureOptions::LINEAR,
                            ))
                        });
                    }
                    if let Some(f) = foreign.as_array_mut().and_then(|a| a.get_mut(i)) {
                        ui.horizontal(|ui| {
                            if theme::hd_crest_frame(ui, state.foreign_crest_tex.as_ref(), 76.0, false, true).clicked() {
                                action = DataAction::GoToCrest(slot);
                            }
                            ui.vertical(|ui| {
                                ui.heading(format!("#{slot:03} · {}", f["name"].as_str().unwrap_or("?")));
                                if ui.add(theme::gold_button(lang.t("Wappen bearbeiten|Edit crest|Modifica stemma"))).clicked() {
                                    action = DataAction::GoToCrest(slot);
                                }
                            });
                        });
                        ui.add_space(6.0);
                        let mut name = f["name"].as_str().unwrap_or("").to_owned();
                        ui.horizontal(|ui| {
                            ui.label("Name (max 19)");
                            if ui.text_edit_singleline(&mut name).changed() && valid_bmp_text(&name, 19) {
                                f["name"] = json!(name);
                                f["club"] = json!(name);
                            }
                        });
                        let mut code = f["country"].as_str().unwrap_or("").to_owned();
                        ui.horizontal(|ui| {
                            ui.label(lang.t("Verband|Association|Federazione"));
                            egui::ComboBox::from_id_salt("for_assoc").selected_text(&code).show_ui(ui, |ui| {
                                if let Some(ca) = coeffs.as_array() {
                                    for c in ca {
                                        let cc = c["code"].as_str().unwrap_or("");
                                        if ui.selectable_value(&mut code, cc.into(), format!("{cc} · {}", c["name"].as_str().unwrap_or(""))).changed() {
                                            f["country"] = json!(code);
                                        }
                                    }
                                }
                            });
                        });
                        let mut str_v = f["strength"].as_u64().unwrap_or(70) as u8;
                        ui.horizontal(|ui| {
                            ui.label(lang.t("Stärke|Strength|Forza"));
                            if ui.add(egui::DragValue::new(&mut str_v).range(1..=99)).changed() {
                                f["strength"] = json!(str_v);
                            }
                            if ui.button(lang.t("Zum Wappen|Go to crest|Vai allo stemma")).clicked() {
                                action = DataAction::GoToCrest(slot);
                            }
                        });
                    }
                });
            });
            if foreign != before {
                pkg.set_json("foreign.json", &foreign)?;
            }
        }
        1 => {
            let mut kits = pkg.json("kits.json")?;
            let before = kits.clone();
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(240.0);
                    egui::ScrollArea::vertical().id_salt("kits_list").max_height(500.0).show(ui, |ui| {
                        if let Some(arr) = kits.as_array() {
                            for (i, k) in arr.iter().enumerate() {
                                ui.selectable_value(&mut state.kit_idx, i, format!("{i:03} {}", k["name"].as_str().unwrap_or("?")));
                            }
                        }
                    });
                });
                ui.separator();
                ui.vertical(|ui| {
                    let i = state.kit_idx.min(199);
                    if let Some(kit) = kits.as_array_mut().and_then(|a| a.get_mut(i)) {
                        ui.heading(format!("#{i:03} · {}", kit["name"].as_str().unwrap_or("?")));
                        ui.horizontal(|ui| {
                            for (side, lbl) in [("home", "Heim|Home|Casa"), ("away", "Auswärts|Away|Trasferta")] {
                                ui.vertical(|ui| {
                                    ui.strong(lang.t(lbl));
                                    let (r, _) = ui.allocate_exact_size(vec2(150.0, 155.0), egui::Sense::hover());
                                    for (idx, part) in ["shirt", "shorts"].iter().enumerate() {
                                        let mut rgb = parse_hex(kit[side][part].as_str().unwrap_or("ffffff"));
                                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                                            kit[side][part] = json!(format!("{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]));
                                        }
                                        let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                        let paint = |x, y, w, h| {
                                            ui.painter().rect_filled(egui::Rect::from_min_size(r.min + vec2(x, y), vec2(w, h)), 4.0, col);
                                        };
                                        if idx == 0 {
                                            paint(12.0, 10.0, 126.0, 34.0);
                                            paint(35.0, 10.0, 80.0, 80.0);
                                        } else {
                                            paint(35.0, 94.0, 38.0, 48.0);
                                            paint(77.0, 94.0, 38.0, 48.0);
                                        }
                                    }
                                });
                            }
                        });
                    }
                });
            });
            if kits != before {
                pkg.set_json("kits.json", &kits)?;
            }
        }
        _ => {
            let mut coeffs = pkg.json("coefficients.json")?;
            let before = coeffs.clone();
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(240.0);
                    egui::ScrollArea::vertical().id_salt("coeff_list").max_height(500.0).show(ui, |ui| {
                        if let Some(arr) = coeffs.as_array() {
                            for (i, c) in arr.iter().enumerate() {
                                ui.selectable_value(&mut state.coeff_idx, i, format!("{:02} {} · {}", i + 1, c["code"].as_str().unwrap_or("?"), c["name"].as_str().unwrap_or("?")));
                            }
                        }
                    });
                });
                ui.separator();
                ui.vertical(|ui| {
                    let i = state.coeff_idx.min(39);
                    if let Some(c) = coeffs.as_array_mut().and_then(|a| a.get_mut(i)) {
                        ui.heading(format!("{} · {}", c["code"].as_str().unwrap_or("?"), c["name"].as_str().unwrap_or("?")));
                        let mut name = c["name"].as_str().unwrap_or("").to_owned();
                        ui.horizontal(|ui| {
                            ui.label("Name");
                            if ui.text_edit_singleline(&mut name).changed() { c["name"] = json!(name); }
                        });
                        ui.label("5 Saisons (0.000 .. 31.875)");
                        let mut sum = 0.0;
                        ui.horizontal(|ui| {
                            if let Some(arr) = c["seasons"].as_array_mut() {
                                for s in arr.iter_mut() {
                                    let mut v = s.as_f64().unwrap_or(0.0);
                                    if ui.add(egui::DragValue::new(&mut v).range(0.0..=31.875).speed(0.05)).changed() {
                                        *s = json!((v * 1000.0).round() / 1000.0);
                                    }
                                    sum += v;
                                }
                            }
                        });
                        c["total"] = json!((sum * 1000.0).round() / 1000.0);
                        ui.strong(format!("Total: {:.3}", sum));
                    }
                });
            });
            if coeffs != before {
                pkg.set_json("coefficients.json", &coeffs)?;
            }
        }
    }

    Ok(action)
}

fn parse_hex_color(hex: &str) -> Option<Color32> {
    let h = hex.trim().trim_start_matches('#');
    if valid_hex_rgb(h) {
        let [r, g, b] = parse_hex(h);
        Some(Color32::from_rgb(r, g, b))
    } else {
        None
    }
}

fn parse_hex(hex: &str) -> [u8; 3] {
    if valid_hex_rgb(hex) {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        ) {
            return [r, g, b];
        }
    }
    [180, 180, 180]
}

fn rgb_from_val(v: &Value) -> [u8; 3] {
    [
        v[0].as_u64().unwrap_or(0) as u8,
        v[1].as_u64().unwrap_or(0) as u8,
        v[2].as_u64().unwrap_or(0) as u8,
    ]
}
