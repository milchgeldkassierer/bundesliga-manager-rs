//! Pure-Rust BMP 2.0 HD Folder & File Browser Modal.
//!
//! Avoids Windows Win32 COM `IFileDialog` (`rfd` / `combase.dll` 0xc0000005 / 0xc000041d crashes
//! caused by shell extensions & COM apartment conflicts with `winit`/`wgpu`).
//! Uses `kernel32::GetDriveTypeW` on Windows to enumerate ONLY local fixed/removable drives
//! in <0.1 ms without touching disconnected network drives.

use eframe::egui::{self, Color32, RichText, vec2};
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{i18n::Lang, theme};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogKind {
    OpenGameFolder,
    PickFile {
        tag: String,
        exts: Vec<String>,
    },
    SaveFile {
        tag: String,
    },
}

pub struct DialogResult {
    pub kind: DialogKind,
    pub path: PathBuf,
}

#[derive(Default)]
pub struct DialogManager {
    active: Option<BrowserState>,
    last_dir: Option<PathBuf>,
}

struct BrowserState {
    kind: DialogKind,
    dir: PathBuf,
    dir_input: String,
    file_name: String,
    selected_entry: Option<PathBuf>,
    entries: Vec<(PathBuf, bool, bool)>, // (path, is_dir, is_bmp2_root)
    err: String,
}

impl BrowserState {
    fn new(kind: DialogKind, start_dir: PathBuf, default_file: String) -> Self {
        let dir = if start_dir.is_dir() {
            start_dir
        } else {
            default_start_dir()
        };
        let mut st = Self {
            kind,
            dir_input: dir.display().to_string(),
            dir,
            file_name: default_file,
            selected_entry: None,
            entries: Vec::new(),
            err: String::new(),
        };
        st.reload();
        st
    }

    fn reload(&mut self) {
        self.err.clear();
        self.entries.clear();
        self.selected_entry = None;
        self.dir_input = self.dir.display().to_string();
        let exts: &[String] = match &self.kind {
            DialogKind::PickFile { exts, .. } => exts.as_slice(),
            _ => &[],
        };
        let show_files = !matches!(self.kind, DialogKind::OpenGameFolder);
        match fs::read_dir(&self.dir) {
            Ok(rd) => {
                let mut dirs = Vec::new();
                let mut files = Vec::new();
                for entry in rd.flatten() {
                    let p = entry.path();
                    if p.is_dir() {
                        let is_bmp = p.join("data/packages").is_dir();
                        dirs.push((p, true, is_bmp));
                    } else if show_files {
                        if exts.is_empty()
                            || p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                                exts.iter().any(|x| x.eq_ignore_ascii_case(e))
                            })
                        {
                            files.push((p, false, false));
                        }
                    }
                }
                dirs.sort_by(|a, b| a.0.file_name().cmp(&b.0.file_name()));
                files.sort_by(|a, b| a.0.file_name().cmp(&b.0.file_name()));
                self.entries.extend(dirs);
                self.entries.extend(files);
            }
            Err(e) => self.err = format!("{e}"),
        }
    }
}

impl DialogManager {
    pub fn is_open(&self) -> bool {
        self.active.is_some()
    }

    pub fn open_folder(&mut self, start_hint: Option<&Path>) {
        let start = start_hint
            .filter(|p| p.is_dir())
            .map(Path::to_path_buf)
            .or_else(|| self.last_dir.clone())
            .unwrap_or_else(default_start_dir);
        self.active = Some(BrowserState::new(
            DialogKind::OpenGameFolder,
            start,
            String::new(),
        ));
    }

    pub fn open_file(&mut self, tag: impl Into<String>, exts: &[&str], start_hint: Option<&Path>) {
        let start = start_hint
            .filter(|p| p.is_dir())
            .map(Path::to_path_buf)
            .or_else(|| self.last_dir.clone())
            .unwrap_or_else(default_start_dir);
        self.active = Some(BrowserState::new(
            DialogKind::PickFile {
                tag: tag.into(),
                exts: exts.iter().map(|s| (*s).to_owned()).collect(),
            },
            start,
            String::new(),
        ));
    }

    pub fn save_file(
        &mut self,
        tag: impl Into<String>,
        default_name: impl Into<String>,
        start_hint: Option<&Path>,
    ) {
        let start = start_hint
            .filter(|p| p.is_dir())
            .map(Path::to_path_buf)
            .or_else(|| self.last_dir.clone())
            .unwrap_or_else(default_start_dir);
        self.active = Some(BrowserState::new(
            DialogKind::SaveFile { tag: tag.into() },
            start,
            default_name.into(),
        ));
    }

    /// Render the BMP 2.0 HD modal browser if open. Returns `Some(DialogResult)` when confirmed.
    pub fn show(&mut self, ctx: &egui::Context, lang: Lang) -> Option<DialogResult> {
        let mut confirmed: Option<DialogResult> = None;
        let mut cancel = false;

        if let Some(st) = &mut self.active {
            let title = match &st.kind {
                DialogKind::OpenGameFolder => lang.t(
                    "BMP-2.0-SPIELORDNER AUSWÄHLEN|SELECT BMP 2.0 GAME FOLDER|SELEZIONA CARTELLA BMP 2.0",
                ),
                DialogKind::PickFile { .. } => {
                    lang.t("DATEI ÖFFNEN|OPEN FILE|APRI FILE")
                }
                DialogKind::SaveFile { .. } => {
                    lang.t("DATEI SPEICHERN|SAVE FILE|SALVA FILE")
                }
            };

            egui::Modal::new("bmp_hd_file_browser".into()).show(ctx, |ui| {
                ui.set_min_width(640.0);
                ui.set_max_width(720.0);

                ui.label(
                    RichText::new(title)
                        .size(16.0)
                        .strong()
                        .color(theme::HD_CREAM),
                );
                ui.separator();

                // Local drives bar (fast, zero network probes!)
                ui.horizontal_wrapped(|ui| {
                    for drv in list_local_drives() {
                        let active_drv = st
                            .dir
                            .to_string_lossy()
                            .to_ascii_uppercase()
                            .starts_with(&drv.to_string_lossy().to_ascii_uppercase());
                        if theme::nav_tab(ui, active_drv, &drv.display().to_string()).clicked() {
                            st.dir = drv;
                            st.reload();
                        }
                    }
                    ui.separator();
                    if ui.button(lang.t(".. Übergeordnet|.. Up|.. Su")).clicked() {
                        if let Some(parent) = st.dir.parent() {
                            st.dir = parent.to_path_buf();
                            st.reload();
                        }
                    }
                });

                // Editable address bar
                ui.horizontal(|ui| {
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut st.dir_input).desired_width(530.0),
                    );
                    let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if enter || ui.button(lang.t("Wechseln|Go|Vai")).clicked() {
                        let p = PathBuf::from(st.dir_input.trim());
                        if p.is_dir() {
                            st.dir = p;
                            st.reload();
                        } else {
                            st.err = lang
                                .t("Ordner existiert nicht|Folder does not exist|Cartella non trovata")
                                .into();
                        }
                    }
                });

                if st.dir.join("data/packages").is_dir() {
                    theme::badge(
                        ui,
                        lang.t("BMP-2.0-Ordner erkannt (data/packages vorhanden)|BMP 2.0 folder detected (data/packages found)|Cartella BMP 2.0 rilevata"),
                        theme::HD_GREEN,
                        theme::ACCENT_EMERALD_BG,
                    );
                }
                if !st.err.is_empty() {
                    ui.colored_label(theme::HD_RED, &st.err);
                }

                ui.add_space(4.0);

                // Directory & file listing
                let mut navigate_to: Option<PathBuf> = None;
                let mut double_clicked_file: Option<PathBuf> = None;
                theme::card_frame().show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("bmp_browser_list")
                        .max_height(330.0)
                        .show(ui, |ui| {
                            ui.set_min_width(590.0);
                            for (p, is_dir, is_bmp) in &st.entries {
                                let name = p
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| p.display().to_string());
                                let is_sel = st.selected_entry.as_ref() == Some(p);
                                ui.horizontal(|ui| {
                                    let prefix = if *is_dir { "[DIR]" } else { "     " };
                                    ui.label(
                                        RichText::new(prefix)
                                            .monospace()
                                            .size(11.0)
                                            .color(if *is_dir { theme::HD_GOLD } else { theme::HD_MUTED }),
                                    );
                                    let resp = ui.selectable_label(
                                        is_sel,
                                        RichText::new(&name).color(if *is_bmp {
                                            theme::HD_GREEN
                                        } else if is_sel {
                                            theme::HD_GOLD
                                        } else {
                                            theme::HD_WHITE
                                        }),
                                    );
                                    if *is_bmp {
                                        theme::badge(ui, "BMP 2.0", theme::HD_GREEN, theme::ACCENT_EMERALD_BG);
                                    }
                                    if resp.clicked() {
                                        st.selected_entry = Some(p.clone());
                                        if !*is_dir {
                                            st.file_name = name.clone();
                                        }
                                    }
                                    if resp.double_clicked() {
                                        if *is_dir {
                                            navigate_to = Some(p.clone());
                                        } else {
                                            double_clicked_file = Some(p.clone());
                                        }
                                    }
                                });
                            }
                        });
                });

                if let Some(next_dir) = navigate_to {
                    st.dir = next_dir;
                    st.reload();
                }

                // Filename input for SaveFile mode
                if matches!(st.kind, DialogKind::SaveFile { .. }) {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(lang.t("Dateiname:|File name:|Nome file:"));
                        ui.add(egui::TextEdit::singleline(&mut st.file_name).desired_width(480.0));
                    });
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let ok_label = match &st.kind {
                        DialogKind::OpenGameFolder => lang.t("OK - Ordner öffnen|OK - Open folder|OK - Apri cartella"),
                        DialogKind::PickFile { .. } => lang.t("OK - Öffnen|OK - Open|OK - Apri"),
                        DialogKind::SaveFile { .. } => lang.t("OK - Speichern|OK - Save|OK - Salva"),
                    };
                    if ui.add(theme::primary_button(ok_label)).clicked() || double_clicked_file.is_some() {
                        let chosen = match &st.kind {
                            DialogKind::OpenGameFolder => {
                                // If a subfolder is highlighted AND it's a BMP root (or any dir), use it; else current dir!
                                st.selected_entry
                                    .as_ref()
                                    .filter(|p| p.is_dir())
                                    .cloned()
                                    .unwrap_or_else(|| st.dir.clone())
                            }
                            DialogKind::PickFile { .. } => {
                                if let Some(f) = double_clicked_file {
                                    f
                                } else if let Some(sel) = st.selected_entry.as_ref().filter(|p| p.is_file()) {
                                    sel.clone()
                                } else {
                                    st.err = lang
                                        .t("Bitte eine Datei auswählen|Please select a file|Seleziona un file")
                                        .into();
                                    return;
                                }
                            }
                            DialogKind::SaveFile { .. } => {
                                let name = st.file_name.trim();
                                if name.is_empty() {
                                    st.err = lang
                                        .t("Bitte einen Dateinamen eingeben|Please enter a file name|Inserisci un nome file")
                                        .into();
                                    return;
                                }
                                st.dir.join(name)
                            }
                        };
                        confirmed = Some(DialogResult {
                            kind: st.kind.clone(),
                            path: chosen,
                        });
                    }
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new(lang.t("Abbrechen|Cancel|Annulla")).color(Color32::WHITE))
                                .min_size(vec2(100.0, 26.0)),
                        )
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });
        }

        if let Some(res) = confirmed {
            self.last_dir = if res.path.is_dir() {
                Some(res.path.clone())
            } else {
                res.path.parent().map(Path::to_path_buf)
            };
            self.active = None;
            return Some(res);
        }
        if cancel {
            self.active = None;
        }
        None
    }
}

fn default_start_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            return parent.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

#[cfg(windows)]
fn list_local_drives() -> Vec<PathBuf> {
    unsafe extern "system" {
        fn GetDriveTypeW(lpRootPathName: *const u16) -> u32;
    }
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    let mut out = Vec::new();
    for letter in b'A'..=b'Z' {
        let wide = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
        let kind = unsafe { GetDriveTypeW(wide.as_ptr()) };
        if kind == DRIVE_FIXED || kind == DRIVE_REMOVABLE {
            out.push(PathBuf::from(format!("{}:\\", letter as char)));
        }
    }
    out
}

#[cfg(not(windows))]
fn list_local_drives() -> Vec<PathBuf> {
    let mut out = vec![PathBuf::from("/")];
    if let Ok(home) = std::env::var("HOME") {
        out.push(PathBuf::from(home));
    }
    out
}
