//! Classic import and archive selection. Use the installed tools next to this
//! editor, never executables found by browsing an arbitrary data directory.
use crate::{dialogs::DialogManager, i18n::Lang, theme};
use anyhow::{Context, Result, ensure};
use eframe::egui;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::Command,
    thread::JoinHandle,
};

#[derive(Default)]
pub struct Classic {
    pub source: String,
    mode: usize,
    scenes: bool,
    inventory: Option<Value>,
    task: Option<JoinHandle<Result<(Value, Option<String>)>>>,
    message: String,
    failed: bool,
}

fn execute(root: &Path, binary: &str, args: &[&str]) -> Result<Vec<u8>> {
    let mut cmd = Command::new(root.join(binary));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd
        .args(args)
        .current_dir(root)
        .output()
        .with_context(|| binary.to_owned())?;
    ensure!(
        out.status.success(),
        "{} {}",
        binary,
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(out.stdout)
}

fn run(root: PathBuf, args: Vec<String>) -> Result<(Value, Option<String>)> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let mut package = None;
    if args.first() == Some(&"--import-classic") {
        let reply: Value = serde_json::from_slice(&execute(&root, "bmh.exe", &args)?)?;
        package = reply["package"]
            .as_str()
            .and_then(|path| Path::new(path).file_stem())
            .map(|s| s.to_string_lossy().into_owned());
    } else if !args.is_empty() {
        execute(&root, "bmp.exe", &args)?;
    }
    let info = serde_json::from_slice(&execute(&root, "bmp.exe", &["poc-assets", "list"])?)?;
    Ok((info, package))
}

impl Classic {
    pub fn busy(&self) -> bool {
        self.task.is_some()
    }

    pub fn update(&mut self, ctx: &egui::Context, lang: Lang) -> bool {
        let Some(task) = self.task.as_ref() else {
            return false;
        };
        if !task.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return false;
        }
        let result = self
            .task
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Classic import failed")));
        self.failed = result.is_err();
        match result {
            Ok((info, id)) => {
                self.inventory = Some(info);
                self.message = if let Some(id) = id {
                    format!(
                        "{} · {id}",
                        lang.t("Datenpaket verfügbar|Package available|Pacchetto disponibile")
                    )
                } else {
                    lang.t("Classic-Verwaltung aktualisiert|Classic library updated|Archivio Classic aggiornato").into()
                };
                true
            }
            Err(e) => {
                self.message = format!("{e:#}");
                false
            }
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        lang: Lang,
        root: &Path,
        dialogs: &mut DialogManager,
        dirty: bool,
    ) {
        let Ok(dir) = std::env::current_exe().map(|p| p.with_file_name("")) else {
            return;
        };
        if dir.canonicalize().ok() != root.canonicalize().ok()
            || !dir.join("bmh.exe").is_file()
            || !dir.join("bmp.exe").is_file()
        {
            ui.label(lang.t("Bitte den Editor direkt aus dem Spielordner neben bmh.exe und bmp.exe starten.|Run the editor from the game folder beside bmh.exe and bmp.exe.|Avvia l’editor dalla cartella del gioco accanto a bmh.exe e bmp.exe."));
            return;
        }
        let mut job = (self.inventory.is_none() && !self.failed).then(Vec::new);
        let busy = self.busy();
        egui::ScrollArea::vertical().id_salt("classic_tools").show(ui,|ui|{
            theme::section_heading(ui,lang.t("Classic importieren|Import Classic|Importa Classic"));
            ui.label(lang.t("Originalordner oder BMMAIN.EXE wählen. Die Quelldateien und Spielstände bleiben unverändert.|Select the original folder or BMMAIN.EXE. Source files and saves remain unchanged.|Scegli la cartella originale o BMMAIN.EXE. I file originali e i salvataggi restano invariati."));
            ui.add_space(6.);
            ui.add_enabled_ui(!busy && !dialogs.is_open(),|ui|{
                ui.horizontal(|ui|{
                    ui.add(egui::TextEdit::singleline(&mut self.source).desired_width((ui.available_width()-155.).max(200.)).hint_text(r"D:\Spiele\BMP"));
                    if ui.button(lang.t("Datei wählen …|Choose file …|Scegli file …")).clicked(){
                        dialogs.open_file("classic_source",&["exe","bat","dat"],None);
                    }
                });
                ui.horizontal_wrapped(|ui|{
                    for (i,label) in ["Grafiken & Schriften|Graphics & fonts|Grafica e caratteri","Mit Vereinsdaten|Include club data|Con dati dei club","Nur Vereinsdaten|Club data only|Solo dati dei club"].iter().enumerate(){
                        ui.selectable_value(&mut self.mode,i,lang.t(label));
                    }
                });
                if self.mode==2 {self.scenes=false;}
                ui.add_enabled(self.mode!=2,egui::Checkbox::new(&mut self.scenes,lang.t("Originale Torszenen aktivieren|Enable original goal scenes|Attiva scene gol originali")));
                if dirty {ui.colored_label(theme::HD_GOLD,lang.t("Bitte zuerst das geänderte Paket speichern.|Save pending package changes first.|Salva prima le modifiche al pacchetto."));}
                if ui.add_enabled(!dirty && !self.source.trim().is_empty(),egui::Button::new(lang.t("Import starten|Start import|Avvia importazione"))).clicked(){
                    let mut args=vec!["--import-classic".into(),self.source.trim().trim_matches('"').to_owned()];
                    if self.mode==1 {args.push("--clubs".into());}
                    if self.mode==2 {args.push("--clubs-only".into());}
                    if self.scenes {args.push("--classic-scenes".into());}
                    job=Some(args);
                }
            });
            ui.add_space(10.);
            if busy {ui.horizontal(|ui|{ui.spinner();ui.label(lang.t("Verarbeitung …|Working …|Elaborazione …"));});}
            else if !self.message.is_empty(){ui.colored_label(if self.failed {theme::HD_RED}else{theme::HD_GREEN},&self.message);}
            theme::rule(ui);
            theme::section_heading(ui,lang.t("Classic-Archive|Classic archives|Archivi Classic"));
            ui.add_enabled_ui(!busy,|ui|{
                ui.horizontal_wrapped(|ui|{
                    if ui.button(lang.t("Aktualisieren|Refresh|Aggiorna")).clicked(){job=Some(vec![]);}
                    if ui.button(lang.t("Nur HD|HD only|Solo HD")).clicked(){job=Some(vec!["poc-assets".into(),"disable".into()]);}
                    if let Some(info)=&self.inventory{
                        ui.separator();
                        ui.label(lang.t("Torszenen|Goal scenes|Scene gol"));
                        let classic=info["classicScenes"]==true;
                        for (name,op,on) in [("HD","hd-scenes",!classic),("Classic","classic-scenes",classic)]{
                            if ui.selectable_label(on,name).clicked(){job=Some(vec!["poc-assets".into(),op.into()]);}
                        }
                    }
                });
                if let Some(info)=&self.inventory {
                    if let Some(list)=info["archives"].as_array() {
                        if list.is_empty(){ui.label(lang.t("Noch kein Archiv importiert.|No archive imported yet.|Nessun archivio importato."));}
                        for entry in list {
                            let name=entry["name"].as_str().unwrap_or_default();
                            let active=info["active"]==name;
                            theme::card_frame().show(ui,|ui|{
                                ui.horizontal_wrapped(|ui|{
                                    ui.colored_label(if active{theme::HD_GOLD}else{theme::HD_CREAM},name);
                                    if let Some(error)=entry["error"].as_str(){ui.colored_label(theme::HD_RED,error);return;}
                                    ui.label(format!("{} {} · {} {}",entry["pictures"],lang.t("Bilder|images|immagini"),entry["scenes"],lang.t("Szenendateien|scene files|file scene")));
                                    if active {ui.colored_label(theme::HD_GREEN,lang.t("Aktiv|Active|Attivo"));}
                                    else if ui.button(lang.t("Aktivieren|Activate|Attiva")).clicked(){job=Some(vec!["poc-assets".into(),"use".into(),name.to_owned()]);}
                                });
                            });
                        }
                    }
                }
            });
        });
        if !busy && let Some(args) = job {
            self.task = Some(std::thread::spawn(move || run(dir, args)));
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore]
    fn import_from_editor() -> Result<()> {
        // Work in a throwaway folder even when using the installed executables.
        let source = PathBuf::from(std::env::var_os("BMP_EDITOR_IMPORT_TEST").unwrap());
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        for name in ["bmp.exe","bmh.exe","SDL2.dll","data/packages/bundesliga-26-27.bmpdata"] {
            let path=root.join(name);
            std::fs::create_dir_all(path.parent().unwrap())?;
            std::fs::copy(source.join(name),path)?;
        }
        let call=|args:&[&str]| run(root.to_owned(),args.iter().map(|x|x.to_string()).collect());
        let original=std::env::var("BMP_IMPORT_SOURCE")?;
        let (info,id)=call(&["--import-classic",&original,"--clubs","--classic-scenes"])?;
        assert!(id.unwrap().starts_with("bmp-"));
        assert_eq!(info["archives"][0]["valid"],true);
        assert_eq!(info["classicScenes"],true);
        let name=info["active"].as_str().unwrap();
        assert_eq!(call(&["poc-assets","disable"])?.0["active"],"off");
        assert_eq!(call(&["poc-assets","use",name])?.0["active"],name);
        assert_eq!(call(&["poc-assets","hd-scenes"])?.0["classicScenes"],false);
        Ok(())
    }
}
