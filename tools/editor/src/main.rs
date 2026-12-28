#![windows_subsystem = "windows"]

mod assets_io;
mod classic;
mod dialogs;
#[path = "pixel2_bridge.rs"]
mod hd;
mod i18n;
#[path="../../../crates/bmp/src/package/compat.rs"]
mod compat;
mod packages;
mod studio;
mod scenes;
mod stadium_editor;
#[cfg(test)]
mod tests;
mod theme;
mod ui_data;
mod ui_media;

// Lightweight shims so BMP 2.0's `crates/bmp/src/hd/pixel2` compiles verbatim inside the editor.
#[allow(dead_code)]
pub(crate) mod package {
    pub fn active() -> bool { false }
    pub fn asset(_name: &str) -> Option<&'static [u8]> { None }
    pub mod profile {
        pub struct WinnerText;
        impl WinnerText {
            pub fn winner(&self, _lang: &str) -> &'static str { "" }
        }
        pub struct Profile {
            pub leagues: [WinnerText; 3],
            pub cup: WinnerText,
        }
        pub fn active() -> Option<&'static Profile> { None }
        pub fn short_cup(fallback: &[u8]) -> &[u8] { fallback }
    }
}
#[allow(dead_code)]
pub(crate) mod assets {
    pub fn folder(_exe: &std::path::Path) -> Option<std::path::PathBuf> { None }
    pub fn bytes(name: &str) -> &'static [u8] {
        #[cfg(test)]
        if name == "Tektur.ttf" {
            return include_bytes!("../../../HD/fonts/Tektur.ttf");
        }
        let _ = name;
        &[]
    }
}
#[allow(dead_code)]
pub(crate) mod video {
    pub fn write_rgb_png(_p: &std::path::Path, _w: u32, _h: u32, _px: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

use dialogs::{DialogKind, DialogManager, DialogResult};
use eframe::egui::{self, Color32, Frame, Margin, RichText, Stroke, vec2};
use i18n::{Lang, TABS};
use packages::{Package, PackageSummary, discover_all, has_careers};
use scenes::SceneEditorState;
use stadium_editor::StadiumEditorState;
use std::path::PathBuf;
use theme::HdArt;
use ui_data::{DataAction, DataUiState};
use ui_media::{MediaAction, MediaUiState};

#[derive(Default)]
struct App {
    lang: Lang,
    game_root: PathBuf,
    path_input: String,
    summaries: Vec<PackageSummary>,
    selected_pkg: Option<usize>,
    pkg: Option<Package>,
    studio:studio::Studio,
    wizard: Option<studio::wizard::Wizard>,
    tab: usize,
    sub_tab_stadium_scene: usize, // 0 = Stadiums, 1 = Scenes
    data_ui: DataUiState,
    media_ui: MediaUiState,
    stadium_ui: StadiumEditorState,
    scene_ui: SceneEditorState,
    dialogs: DialogManager,
    classic: classic::Classic,
    completed_dialog: Option<DialogResult>,
    hd_art: HdArt,
    status: String,
    error: String,
    confirm_save: bool,
}

fn config_ini_path() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|d| d.join("BMP2026Eddi.ini"))
}

fn is_game_root(p:&std::path::Path)->bool{
    p.join("data/packages").is_dir() || (p.join("data/texts").is_dir() && p.join("assets/HD").is_dir())
}

fn load_saved_game_root() -> Option<PathBuf> {
    let raw = std::fs::read_to_string(config_ini_path()?).ok()?;
    let p = PathBuf::from(raw.trim());
    is_game_root(&p).then_some(p)
}

fn save_game_root_ini(root: &std::path::Path) {
    if let Some(ini) = config_ini_path() {
        let _ = std::fs::write(ini, root.display().to_string());
    }
}

fn resolve_game_root(input: &std::path::Path) -> PathBuf {
    // 1. Direct match: <dir>/data/packages
    if is_game_root(input) {
        return input.to_path_buf();
    }
    // 2. User picked <dir>/data
    if input.join("packages").is_dir() {
        if let Some(parent) = input.parent() {
            if parent.join("data/packages").is_dir() {
                return parent.to_path_buf();
            }
        }
    }
    // 3. User picked <dir>/data/packages directly
    if input
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("packages"))
    {
        if let Some(root) = input.parent().and_then(|p| p.parent()) {
            if root.join("data/packages").is_dir() {
                return root.to_path_buf();
            }
        }
    }
    // 4. User picked a parent folder containing a BMP 2.0 subfolder (e.g. D:\OpenBMP -> BMP 2.0 POC)
    if let Ok(rd) = std::fs::read_dir(input) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() && p.join("data/packages").is_dir() {
                return p;
            }
        }
    }
    input.to_path_buf()
}

impl App {
    fn open_game_root(&mut self, root: PathBuf) {
        if self.classic.busy() {return;}
        self.error.clear();
        self.status.clear();
        let resolved = resolve_game_root(&root);
        self.path_input = resolved.display().to_string();
        match discover_all(&resolved) {
            Ok(list) => {
                save_game_root_ini(&resolved);
                self.classic = classic::Classic::default();
                self.game_root = resolved;
                self.summaries = list;
                self.selected_pkg = None;
                self.pkg = None;
                self.stadium_ui.loaded_pkg_id.clear();
                self.scene_ui.loaded_root.clear();
                self.media_ui.loaded_root.clear();
                if let Some(first_ok) = self.summaries.iter().position(|s| s.error.is_none()) {
                    self.open_package_idx(first_ok);
                }
            }
            Err(e) => self.error = format!("{e:#} ({})", resolved.display()),
        }
    }

    fn refresh_summaries(&mut self) {
        if let Ok(list) = discover_all(&self.game_root) {
            self.selected_pkg = self.pkg.as_ref().and_then(|pkg| list.iter().position(|s|s.path==pkg.path));
            self.summaries = list;
        }
    }

    fn open_package_idx(&mut self, idx: usize) {
        self.error.clear();
        if let Some(s) = self.summaries.get(idx) {
            match Package::open(&s.path) {
                Ok(p) => {
                    self.selected_pkg = Some(idx);
                    self.studio.start(&p);
                    self.pkg = Some(p);
                    self.media_ui.previews.clear();
                    self.data_ui.copy_id.clear();
                    self.data_ui.copy_name.clear();
                    self.stadium_ui.loaded_pkg_id.clear();
                }
                Err(e) => {
                    self.selected_pkg = Some(idx);
                    self.pkg = None;
                    self.error = format!("{e:#}");
                }
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let lang = self.lang;
        if self.classic.busy() && ctx.input(|i|i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.status=lang.t("Bitte den laufenden Vorgang abwarten.|Wait for the current operation to finish.|Attendi la fine dell'operazione.").into();
        }
        if self.classic.update(ctx,lang) {
            self.status.clear();
            self.refresh_summaries();
            if !self.scene_ui.dirty {self.scene_ui.loaded_root.clear();}
        }
        // Render pure-Rust BMP 2.0 HD Folder/File Browser Modal if open (zero COM / combase.dll!)
        if let Some(res) = self.dialogs.show(ctx, lang) {
            match res.kind {
                DialogKind::PickFile { ref tag, .. } if tag == "classic_source" => {
                    self.classic.source = res.path.display().to_string();
                }
                DialogKind::OpenGameFolder => {
                    self.open_game_root(res.path);
                }
                _ => {
                    self.completed_dialog = Some(res);
                }
            }
        }

        if let Some(wizard)=&mut self.wizard {
            use studio::wizard::Outcome;
            match wizard.run(ctx,&self.game_root,lang,&mut self.dialogs,&mut self.completed_dialog) {
                Outcome::Stay=>{},
                outcome=>{
                    self.wizard=None;
                    self.completed_dialog=None;
                    self.error.clear();
                    if let Outcome::Created(path)=outcome {
                        self.refresh_summaries();
                        if let Some(i)=self.summaries.iter().position(|s|s.path==path){
                            self.open_package_idx(i);
                        }
                        self.status=format!("{} · {}",lang.t("Paket erstellt|Package created|Pacchetto creato"),path.display());
                    }
                }
            }
            return;
        }

        // Support dragging a BMP 2.0 game folder straight onto the window
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .first()
                .and_then(|f| f.path.clone())
        });
        if let Some(p) = dropped && !self.dialogs.is_open() && !self.classic.busy() {
            let dir = if p.is_dir() {
                p
            } else {
                p.parent().map(PathBuf::from).unwrap_or(p)
            };
            if self.tab == 8 && (dir.join("PIC").is_dir() || dir.join("data/PIC").is_dir()) {
                self.classic.source = dir.display().to_string();
            } else if self.pkg.as_ref().is_some_and(|p|p.dirty) || self.scene_ui.dirty {
                self.error=lang.t("Bitte zuerst speichern.|Please save first.|Salva prima.").into();
            } else {
                self.open_game_root(dir);
            }
        }

        // Dynamically load BMP 2.0 HD artwork & Tektur font from `<game_root>/assets/HD/`
        self.hd_art.ensure_loaded(ctx, &self.game_root);

        let is_dirty = self.pkg.as_ref().is_some_and(|p| p.dirty);

        // Single unified BMP 2.0 HD brushed-steel top bar (tight, serious desktop chrome)
        egui::TopBottomPanel::top("bmp_hd_top")
            .frame(theme::steel_plate_frame())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("BMP2026Eddi")
                            .text_style(egui::TextStyle::Heading)
                            .color(theme::HD_CREAM),
                    );
                    ui.add_space(6.0);
                    ui.separator();

                    // Open Game Folder (pure-Rust BMP 2.0 HD browser - zero COM!)
                    let open_btn = if let Some(ico) = &self.hd_art.icon_open {
                        egui::Button::image_and_text(
                            egui::Image::new(ico).fit_to_exact_size(vec2(18.0, 15.0)),
                            lang.t("Spielordner|Open folder|Apri cartella"),
                        )
                    } else {
                        egui::Button::new(lang.t("Spielordner öffnen|Open game folder|Apri cartella"))
                    };
                    if ui.add_enabled(!is_dirty && !self.scene_ui.dirty && !self.classic.busy() && !self.dialogs.is_open(), open_btn).clicked() {
                        let hint = (!self.game_root.as_os_str().is_empty())
                            .then_some(self.game_root.as_path());
                        self.dialogs.open_folder(hint);
                    }

                    // Save Package (with authentic floppy-disk HD icon)
                    let save_text = format!(
                        "{}{}",
                        lang.t("Speichern|Save|Salva"),
                        if is_dirty { " *" } else { "" }
                    );
                    let save_btn = if let Some(ico) = &self.hd_art.icon_save {
                        egui::Button::image_and_text(
                            egui::Image::new(ico).fit_to_exact_size(vec2(18.0, 15.0)),
                            RichText::new(&save_text).strong().color(theme::HD_CREAM),
                        )
                        .fill(Color32::from_rgb(24, 60, 120))
                        .stroke(Stroke::new(1.2, theme::HD_GOLD))
                    } else {
                        theme::primary_button(&save_text)
                    };
                    let save_clicked = ui.add_enabled(is_dirty, save_btn).clicked()
                        || (is_dirty
                            && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)));
                    if save_clicked {
                        self.confirm_save = true;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (i, code) in ["IT", "EN", "DE"].iter().enumerate() {
                            let idx = 2 - i;
                            if theme::nav_tab(ui, self.lang.0 == idx, code).clicked() {
                                self.lang.0 = idx;
                            }
                        }
                        if let Some(p) = &self.pkg {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(format!("{}  ({})", p.name(), p.id()))
                                    .strong()
                                    .color(if is_dirty { theme::HD_GOLD } else { theme::HD_CREAM }),
                            );
                        }
                    });
                });
            });

        // Authentic BMP 2.0 HD Office-Style Left Navigation Rail
        if !self.game_root.as_os_str().is_empty() {
            egui::SidePanel::left("bmp_hd_sidebar")
                .resizable(false)
                .exact_width(196.0)
                .frame(Frame::NONE.fill(theme::SLATE_MID).inner_margin(Margin::same(0)))
                .show(ctx, |ui| {
                    let full = ui.max_rect();
                    theme::paint_slate_backdrop(ui, full, &self.hd_art);
                    Frame::NONE
                        .inner_margin(Margin::symmetric(8, 10))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical().id_salt("navigation").show(ui, |ui| {
                            for (i, t) in TABS.iter().enumerate() {
                                let icon = self.hd_art.tab_icons.get(i).and_then(|o| o.as_ref());
                                if theme::hd_office_tile(ui, self.tab == i, icon, lang.t(t)).clicked() {
                                    self.tab = i;
                                    self.error.clear();
                                    self.scene_ui.playing = false;
                                }
                                ui.add_space(4.0);
                            }
                            });
                        });
                    ui.painter().line_segment(
                        [full.right_top(), full.right_bottom()],
                        Stroke::new(1.5, theme::STONE_HI),
                    );
                });
        }

        // Bottom Status Bar (Riveted Steel Strip)
        egui::TopBottomPanel::bottom("statusbar")
            .frame(theme::steel_plate_frame())
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(p) = &mut self.pkg {
                        self.studio.toolbar(ui,p,lang);
                        ui.label(
                            RichText::new(format!("{} ({})", p.name(), p.id()))
                                .strong()
                                .color(theme::HD_CREAM),
                        );
                        ui.separator();
                    }
                    ui.label(
                        RichText::new(self.game_root.display().to_string())
                            .size(11.5)
                            .color(theme::HD_WHITE),
                    );
                    if !self.status.is_empty() {
                        ui.separator();
                        ui.colored_label(theme::HD_GREEN, &self.status);
                    }
                    if !self.error.is_empty() {
                        ui.separator();
                        ui.colored_label(theme::HD_RED, &self.error);
                    }
                });
            });

        // Central Workspace on authentic BMP 2.0 HD Brushed Slate Backdrop
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(theme::SLATE_MID).inner_margin(Margin::same(0)))
            .show(ctx, |ui| {
                let bg_rect = ui.max_rect();
                theme::paint_slate_backdrop(ui, bg_rect, &self.hd_art);

                Frame::NONE.inner_margin(Margin::same(12)).show(ui, |ui| {
                    if self.game_root.as_os_str().is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(140.0);
                            theme::hero_card_frame().show(ui, |ui| {
                                ui.set_max_width(560.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new("BMP2026Eddi · 2.0 HD")
                                            .size(22.0)
                                            .strong()
                                            .color(theme::HD_CREAM),
                                    );
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(lang.t(
                                            "Bitte einen BMP-2.0-Spielordner (mit data/packages) öffnen oder hier hineinziehen.|Please open or drop a BMP 2.0 game folder (containing data/packages).|Apri o trascina una cartella BMP 2.0 (con data/packages).",
                                        ))
                                        .color(theme::HD_MUTED),
                                    );
                                    ui.add_space(12.0);
                                    ui.horizontal(|ui| {
                                        let te = ui.add(
                                            egui::TextEdit::singleline(&mut self.path_input)
                                                .desired_width(350.0)
                                                .hint_text(lang.t(
                                                    "Pfad zum BMP-2.0-Ordner eingeben ...|Enter path to BMP 2.0 folder ...|Inserisci percorso BMP 2.0 ...",
                                                )),
                                        );
                                        let enter_pressed = te.lost_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        let open_clicked = ui
                                            .add(theme::primary_button(lang.t("Öffnen|Open|Apri")))
                                            .clicked();
                                        if open_clicked || enter_pressed {
                                            let trimmed = self.path_input.trim();
                                            if !trimmed.is_empty() {
                                                self.open_game_root(PathBuf::from(trimmed));
                                            } else {
                                                self.dialogs.open_folder(None);
                                            }
                                        }
                                        if ui
                                            .add_enabled(
                                                !self.dialogs.is_open(),
                                                egui::Button::new(lang.t("Durchsuchen ...|Browse ...|Sfoglia ...")),
                                            )
                                            .clicked()
                                        {
                                            self.dialogs.open_folder(None);
                                        }
                                    });
                                    if !self.error.is_empty() {
                                        ui.add_space(6.0);
                                        ui.colored_label(theme::HD_RED, &self.error);
                                    }
                                    ui.add_space(6.0);
                                });
                            });
                        });
                        return;
                    }

                    let res: anyhow::Result<()> = (|| {
                        match self.tab {
                            0 => {
                                let ready=!is_dirty && !self.scene_ui.dirty && !self.classic.busy();
                                ui.horizontal_wrapped(|ui|{
                                    if ui.add_enabled(ready,theme::primary_button(lang.t("Neu ohne Vorlage|New without template|Nuovo senza modello")))
                                        .on_hover_text(lang.t("Mit eingebauten fiktiven Vereinen, Kadern, Wappen und Pokalen starten.|Start with built-in fictional clubs, squads, crests and trophies.|Inizia con club, rose, stemmi e trofei di fantasia integrati.")).clicked(){
                                        match studio::wizard::Wizard::without_template(lang){
                                            Ok(w)=>{self.wizard=Some(w);self.error.clear();},
                                            Err(e)=>self.error=format!("{e:#}"),
                                        }
                                    }
                                    if let Some(p)=&self.pkg {
                                        if ui.add_enabled(ready,egui::Button::new(lang.t("Neu aus Vorlage|New from template|Nuovo da modello"))).clicked(){
                                            match studio::wizard::Wizard::new(p){
                                                Ok(w)=>{self.wizard=Some(w);self.error.clear();},
                                                Err(e)=>self.error=format!("{e:#}"),
                                            }
                                        }
                                        if ui.add_enabled(ready,egui::Button::new(lang.t("Saisonwechsel|New season|Cambio stagione"))).clicked(){
                                            match studio::wizard::Wizard::next_season(p){
                                                Ok(w)=>{self.wizard=Some(w);self.error.clear();},
                                                Err(e)=>self.error=format!("{e:#}"),
                                            }
                                        }
                                        ui.label(format!("{} · {}",lang.t("Vorlage|Template|Modello"),p.name()));
                                    }
                                    if is_dirty || self.scene_ui.dirty {ui.label(lang.t("Zuerst speichern|Save first|Salva prima"));}
                                });
                                if self.summaries.is_empty(){
                                    ui.add_space(12.);
                                    theme::card_frame().show(ui,|ui|{
                                        ui.heading(lang.t("Dein erstes Paket|Your first package|Il tuo primo pacchetto"));
                                        ui.label(lang.t("Mit „Neu ohne Vorlage“ startest du mit 64 fiktiven Vereinen, 136 internationalen Gegnern und fünf Pokalen. Erst der fertige Entwurf wird installiert.|Use New without template to start with 64 fictional clubs, 136 international opponents and five trophies. Only the finished draft will be installed.|Scegli Nuovo senza modello per iniziare con 64 club di fantasia, 136 avversari internazionali e cinque trofei. Viene installata solo la bozza completata."));
                                    });
                                    return Ok(());
                                }
                                match ui_data::packages_tab(
                                    ui,
                                    lang,
                                    &self.summaries,
                                    self.selected_pkg,
                                    self.pkg.as_ref(),
                                    &mut self.data_ui,
                                )? {
                                    DataAction::OpenPackage(i) => self.open_package_idx(i),
                                    DataAction::ReloadPackages(msg) => {
                                        self.status = msg;
                                        self.refresh_summaries();
                                    }
                                    DataAction::CreateCopy { id, name } => {
                                        if let Some(p) = &self.pkg {
                                            let dst = self
                                                .game_root
                                                .join("data/packages")
                                                .join(format!("{id}.bmpdata"));
                                            p.write_copy(&dst, &id, &name)?;
                                            self.status = format!("Kopie erstellt: {id}.bmpdata");
                                            self.refresh_summaries();
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            1 => {
                                if let Some(p) = &mut self.pkg {
                                    if let DataAction::GoToCrest(slot) = ui_data::clubs_and_leagues_tab(
                                        ui,
                                        lang,
                                        &self.game_root,
                                        p,
                                        &mut self.data_ui,
                                    )? {
                                        self.media_ui.crest_slot = slot;
                                        self.tab = 4;
                                    }
                                } else {
                                    ui.label(lang.t("Kein gültiges Paket geöffnet.|No valid package open.|Nessun pacchetto valido aperto."));
                                }
                            }
                            2 => {
                                if let Some(p) = &mut self.pkg {
                                    ui_data::squads_tab(ui, lang, p, &mut self.data_ui)?;
                                } else {
                                    ui.label(lang.t("Kein gültiges Paket geöffnet.|No valid package open.|Nessun pacchetto valido aperto."));
                                }
                            }
                            3 => {
                                if let Some(p) = &mut self.pkg {
                                    if let DataAction::GoToCrest(slot) =
                                        ui_data::europe_and_kits_tab(ui, lang, p, &mut self.data_ui)?
                                    {
                                        self.media_ui.crest_slot = slot;
                                        self.tab = 4;
                                    }
                                } else {
                                    ui.label(lang.t("Kein gültiges Paket geöffnet.|No valid package open.|Nessun pacchetto valido aperto."));
                                }
                            }
                            4 => {
                                if let Some(p) = &mut self.pkg {
                                    let (act, st) = ui_media::crests_tab(
                                        ui,
                                        lang,
                                        p,
                                        &mut self.media_ui,
                                        &mut self.dialogs,
                                        &mut self.completed_dialog,
                                    )?;
                                    if let Some(s) = st {
                                        self.status = s;
                                    }
                                    if let MediaAction::BackToClub(slot) = act {
                                        if slot < 64 {
                                            self.data_ui.club = slot;
                                            self.data_ui.sub_tab_clubs = 0;
                                            self.tab = 1;
                                        } else {
                                            self.data_ui.foreign_idx = slot - 64;
                                            self.data_ui.sub_tab_euro = 0;
                                            self.tab = 3;
                                        }
                                    }
                                }
                            }
                            5 => {
                                if let Some(p) = &mut self.pkg {
                                    if let Some(s) = ui_media::portraits_tab(
                                        ui,
                                        lang,
                                        p,
                                        &mut self.media_ui,
                                        &mut self.dialogs,
                                        &mut self.completed_dialog,
                                    )? {
                                        self.status = s;
                                    }
                                }
                            }
                            6 => {
                                if let Some(s) = ui_media::graphics_tab(
                                    ui,
                                    lang,
                                    &self.game_root,
                                    self.pkg.as_mut(),
                                    &mut self.media_ui,
                                    &mut self.dialogs,
                                    &mut self.completed_dialog,
                                )? {
                                    self.status = s;
                                }
                            }
                            9 => if let Some(p)=&mut self.pkg {
                                self.studio.ui(ui,lang,&self.game_root,p,&mut self.data_ui.club,&mut self.dialogs,&mut self.completed_dialog)?;
                            },
                            8 => self.classic.ui(ui, lang, &self.game_root, &mut self.dialogs, is_dirty),
                            _ => {
                                ui.horizontal(|ui| {
                                    if theme::nav_tab(
                                        ui,
                                        self.sub_tab_stadium_scene == 0,
                                        lang.t("Stadioneditor (Stadien.zip)|Stadium editor (Stadien.zip)|Editor stadi"),
                                    )
                                    .clicked()
                                    {
                                        self.sub_tab_stadium_scene = 0;
                                    }
                                    if theme::nav_tab(
                                        ui,
                                        self.sub_tab_stadium_scene == 1,
                                        lang.t("Spielszenen (scenes.zip)|Match scenes (scenes.zip)|Scene di gioco"),
                                    )
                                    .clicked()
                                    {
                                        self.sub_tab_stadium_scene = 1;
                                    }
                                });
                                ui.add_space(6.0);
                                if self.sub_tab_stadium_scene == 0 {
                                    if let Some(p) = &mut self.pkg {
                                        if let Some(s) = self.stadium_ui.ui(
                                            ui,
                                            lang,
                                            &self.game_root,
                                            p,
                                            &mut self.dialogs,
                                            &mut self.completed_dialog,
                                            true,
                                        )? {
                                            self.status = s;
                                        }
                                    }
                                } else if let Some(s) =
                                    self.scene_ui.ui(ui, lang, &self.game_root, self.pkg.as_ref())?
                                {
                                    self.status = s;
                                }
                            }
                        }
                        Ok(())
                    })();
                    if let Err(e) = res {
                        self.error = format!("{e:#}");
                    }
                });
            });

        if let Some(p)=&self.pkg {self.studio.track(p);}
        if std::mem::take(&mut self.studio.reset){
            self.media_ui.previews.clear();
            self.data_ui.crest_tex=None;
            self.data_ui.foreign_crest_tex=None;
            self.stadium_ui.loaded_pkg_id.clear();
        }
        // Save confirmation modal (with career-protection copy offer!)
        if self.confirm_save {
            egui::Modal::new("save_pkg_modal".into()).show(ctx, |ui| {
                ui.heading(lang.t("Paket speichern?|Save package?|Salvare il pacchetto?"));
                if let Some(p) = &self.pkg {
                    ui.label(format!("{} ({}) -> Format 2 (+ .bmpdata.bak)", p.name(), p.id()));
                    if p.structural_change && has_careers(&self.game_root, p.id()) {
                        ui.colored_label(
                            theme::HD_GOLD,
                            lang.t(
                                "Karriere vorhanden - Strukturänderung besser als Kopie speichern!|Existing career detected - save structural changes as a copy!|Carriera esistente - salva le modifiche strutturali come copia!",
                            ),
                        );
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(theme::primary_button(lang.t("Speichern|Save|Salva")))
                        .clicked()
                    {
                        if let Some(p) = &mut self.pkg {
                            match p.save() {
                                Ok(()) => {
                                    self.studio.start(p);
                                    self.status = lang
                                        .t("Paket in Format 2 gespeichert (+ .bak)|Saved in Format 2 (+ .bak)|Salvato in Formato 2")
                                        .into();
                                    self.error.clear();
                                    self.refresh_summaries();
                                }
                                Err(e) => self.error = format!("{e:#}"),
                            }
                        }
                        self.confirm_save = false;
                    }
                    if ui.button(lang.t("Abbrechen|Cancel|Annulla")).clicked() {
                        self.confirm_save = false;
                    }
                });
            });
        }
    }
}

fn main() -> eframe::Result {
    let mut app = App::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut path_arg: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--tab" && i + 1 < args.len() {
            if let Ok(t) = args[i + 1].parse::<usize>() {
                app.tab = t;
            }
            i += 2;
        } else if args[i] == "--workshop" {
            app.tab = 9;
            i += 1;
        } else if args[i] == "--classic" {
            app.tab = 8;
            i += 1;
        } else if args[i] == "--scene" {
            app.tab = 7;
            app.sub_tab_stadium_scene = 1;
            i += 1;
        } else {
            if path_arg.is_none() {
                path_arg = Some(PathBuf::from(&args[i]));
            }
            i += 1;
        }
    }
    let initial = path_arg
        .or_else(|| {
            let exe_dir = std::env::current_exe().ok()?.parent()?.to_owned();
            is_game_root(&exe_dir).then_some(exe_dir)
        })
        .or_else(|| {
            let cwd = std::env::current_dir().ok()?;
            is_game_root(&cwd).then_some(cwd)
        })
        .or_else(load_saved_game_root);
    if let Some(root) = initial {
        app.open_game_root(root);
    }
    let res = eframe::run_native(
        "BMP2026Eddi · 2.0 HD",
        eframe::NativeOptions {
            // Standalone editor: terminate via eframe after save_and_destroy.
            // Returning to winit can crash combase during WM_DESTROY on Windows.
            run_and_return: !cfg!(windows),
            viewport: egui::ViewportBuilder::default()
                .with_inner_size(vec2(1340.0, 860.0))
                .with_min_inner_size(vec2(800.0, 540.0))
                // winit registers OLE here and revokes the drop target on WM_DESTROY.
                .with_drag_and_drop(true),
            ..Default::default()
        },
        Box::new(|cc| {
            theme::apply_theme(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    );
    if let Err(ref e) = res {
        let _ = std::fs::write(
            std::env::temp_dir().join("BMP2026Eddi_error.log"),
            format!("{e:?}\n"),
        );
    }
    res
}
