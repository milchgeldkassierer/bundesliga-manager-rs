//! Detached package draft. Nothing is installed until the verified copy is committed.
use super::*;
mod season;
#[cfg(test)]
mod tests;
use crate::{
    theme,
    ui_data::{self, DataUiState},
    ui_media::{self, MediaUiState},
};
use std::path::PathBuf;
use std::thread::JoinHandle;

pub enum Outcome {
    Stay,
    Discard,
    Created(PathBuf),
}
const STEPS: [&str; 6] = [
    "Paket|Package|Pacchetto",
    "Ligen|Leagues|Campionati",
    "Daten & CSV|Data & CSV|Dati e CSV",
    "Wappen & Trikots|Crests & kits|Stemmi e divise",
    "Stadion & Pokale|Stadium & cups|Stadio e coppe",
    "Abschluss|Finish|Conferma",
];
pub struct Wizard {
    season: Option<season::Season>,
    transfers: bool,
    draft: Package,
    source: String,
    id: String,
    name: String,
    desc: [String; 3],
    step: usize,
    media_tab: usize,
    art_tab: usize,
    studio: Studio,
    data: DataUiState,
    media: MediaUiState,
    stadium: StadiumEditorState,
    status: String,
    err: String,
    confirm: bool,
    checked: bool,
    check: Option<JoinHandle<Result<String>>>,
}
fn target(root: &Path, id: &str) -> Result<PathBuf> {
    ensure!(
        valid_id(id)
            && !matches!(
                id,
                "mod2026" | "bundesliga-26-27" | "con" | "aux" | "prn" | "nul"
            )
            && !(id.len() == 4
                && (id.starts_with("com") || id.starts_with("lpt"))
                && id.as_bytes()[3].is_ascii_digit()),
        "ID: a-z, 0-9, - (1–40)"
    );
    let path = root.join("data/packages").join(format!("{id}.bmpdata"));
    ensure!(
        !path.try_exists()?
            && !path.with_extension("disabled").try_exists()?
            && !root.join("saves").join(id).try_exists()?,
        "ID {id} · Paket, Sperrdatei oder Spielstand vorhanden / already in use"
    );
    Ok(path)
}
impl Wizard {
    pub fn without_template(l:Lang) -> Result<Self> {
        let mut wizard=Self::new(&Package::fictional()?)?;
        wizard.source=l.t("Fiktive Basis|Fictional data|Dati di fantasia").to_owned();
        Ok(wizard)
    }

    pub fn new(template: &Package) -> Result<Self> {
        let mut draft = template.clone();
        draft.prepare_format2()?;
        draft.manifest["enabled"] = json!(true);
        let mut studio = Studio::default();
        studio.start(&draft);
        studio.csv_idx = 1;
        Ok(Self {
            season: None,
            transfers: false,
            draft,
            source: template.name().to_owned(),
            id: String::new(),
            name: String::new(),
            desc: Default::default(),
            step: 0,
            media_tab: 0,
            art_tab: 0,
            studio,
            data: DataUiState {
                sub_tab_clubs: 1,
                sub_tab_euro: 1,
                ..Default::default()
            },
            media: Default::default(),
            stadium: Default::default(),
            status: String::new(),
            err: String::new(),
            confirm: false,
            checked: false,
            check: None,
        })
    }
    fn identify(&mut self, root: &Path) -> Result<PathBuf> {
        let dst = target(root, &self.id)?;
        ensure!(valid_name(&self.name), "Name (1–64)");
        let mut descriptions = json!({});
        for (lang, s) in ["de", "en", "it"].iter().zip(&self.desc) {
            if !s.trim().is_empty() {
                descriptions[*lang] = json!(s.trim())
            }
        }
        self.draft.path = dst.clone();
        self.draft.manifest["id"] = json!(self.id);
        self.draft.manifest["name"] = json!(self.name.trim());
        self.draft.manifest["description"] = descriptions;
        self.draft.sync_manifest_entry()?;
        Ok(dst)
    }
    fn details(&mut self, ui: &mut Ui, l: Lang, root: &Path) -> Result<()> {
        ui.heading(l.t("Ein neues Datenpaket anlegen|Create a data package|Nuovo pacchetto dati"));
        ui.label(l.t("Die Vorlage bleibt unverändert. Überspringe Schritte, um deren Daten zu behalten.|The template stays unchanged. Skip steps to keep its data.|Il modello rimane invariato. Salta i passaggi per mantenere i dati."));
        ui.add_space(12.);
        egui::Grid::new("identity")
            .spacing([18., 10.])
            .show(ui, |ui| {
                for (key, s, limit) in [("ID", &mut self.id, 40), ("Name", &mut self.name, 64)] {
                    ui.label(key);
                    ui.add(
                        egui::TextEdit::singleline(s)
                            .desired_width(350.)
                            .char_limit(limit),
                    );
                    ui.end_row();
                }
                for (label, v) in ["DE", "EN", "IT"].iter().zip(&mut self.desc) {
                    ui.label(*label);
                    ui.add(
                        egui::TextEdit::multiline(v)
                            .desired_width(350.)
                            .desired_rows(2),
                    );
                    ui.end_row();
                }
            });
        ui.label(l.t("Beschreibung optional · Englisch dient als Ersatztext.|Description optional · English is the fallback.|Descrizione facoltativa · Inglese come alternativa."));
        ui.label(l.t("Freie ID mit Kleinbuchstaben, Zahlen und Bindestrichen, z. B. meine-liga-26.|Use a new ID with lower-case letters, digits and hyphens, e.g. my-league-26.|ID nuovo con minuscole, numeri e trattini, es. lega-26."));
        ui.strong(format!(
            "{} · {}",
            l.t("Startjahr|Start year|Anno iniziale"),
            self.draft.start_year()
        ));
        let path = self.identify(root)?;
        ui.colored_label(theme::HD_GOLD, path.display().to_string());
        Ok(())
    }
    fn finish(&mut self, ui: &mut Ui, root: &Path, l: Lang) -> Result<Outcome> {
        let path = self.identify(root)?;
        let p = &mut self.draft;
        let rules = p.json("competitions.json")?;
        let s = p.json("squads.json")?;
        ui.heading(p.name());
        ui.monospace(path.display().to_string());
        ui.label(format!(
            "{} / {} · {} · {} · {} · {}",
            text(&rules["country"]),
            text(&rules["association"]),
            text(&rules["leagues"][0]["name"]),
            text(&rules["leagues"][1]["name"]),
            text(&rules["leagues"][2]["name"]),
            text(&rules["nationalCup"]["name"])
        ));
        ui.label(format!(
            "{} / {} / {}   ·   64 {}   ·   {} {}",
            rules["leagues"][0]["teamCount"],
            rules["leagues"][1]["teamCount"],
            rules["leagues"][2]["teamCount"],
            l.t("Vereine|clubs|club"),
            (0..64).map(|i| players(&s, i).len()).sum::<usize>(),
            l.t("Spieler|players|giocatori")
        ));
        ui.separator();
        if self.check.is_none() && ui.button(
            l.t("Entwurf mit bmp2026.exe prüfen|Check draft with bmp2026.exe|Verifica con bmp2026.exe")
        ).clicked(){
 self.err.clear();self.checked=false;
 p.prepare_format2()?;p.validate()?;
 self.studio.notes=audit(p,l)?;
 let q=p.clone();let dir=root.to_owned();
 self.check=Some(std::thread::spawn(move||sandbox(&dir,&q,false,None).map(|r|r.0)));
 }
        if self.check.as_ref().is_some_and(|job| job.is_finished()) {
            let msg = self
                .check
                .take()
                .unwrap()
                .join()
                .map_err(|_| anyhow::anyhow!("Check"))??;
            self.status = msg;
            self.checked = true;
        }
        if self.checked {
            ui.colored_label(theme::HD_GREEN,l.t("Spiel hat den Entwurf geladen.|Game loaded the draft.|Bozza caricata dal gioco."));
            if ui
                .add(theme::primary_button(l.t(
                    "Paket erstellen und öffnen|Create and open package|Crea e apri pacchetto",
                )))
                .clicked()
            {
                p.write_copy(&path, p.id(), p.name())?;
                return Ok(Outcome::Created(path));
            }
            ui.collapsing(
                format!(
                    "{} ({})",
                    l.t("Hinweise|Notes|Avvisi"),
                    self.studio.notes.len()
                ),
                |ui| {
                    for (_, s) in &self.studio.notes {
                        ui.label(s);
                    }
                },
            );
            ui.collapsing("poc-check", |ui| {
                ui.monospace(&self.status);
            });
        }
        Ok(Outcome::Stay)
    }
    fn body(
        &mut self,
        ui: &mut Ui,
        root: &Path,
        l: Lang,
        d: &mut DialogManager,
        done: &mut Option<DialogResult>,
    ) -> Result<Outcome> {
        if let Some(plan) = &mut self.season {
            if done.is_some() {
                self.err.clear();
            }
            if plan.screen(ui, l, d, done)? {
                self.draft = plan.apply(&self.draft)?;
                self.studio.start(&self.draft);
                self.studio.csv_idx = 1;
                self.season = None;
                self.transfers = true;
                self.err.clear();
                ui.ctx().request_repaint();
            }
            return Ok(Outcome::Stay);
        }
        if done.as_ref().is_some_and(|r|matches!(&r.kind,DialogKind::SaveFile{tag}|DialogKind::PickFile{tag,..} if tag.starts_with("studio_"))){
 self.err.clear();self.studio.receive(&mut self.draft,done.take().unwrap(),l)?;
 }
        let p = &mut self.draft;
        if self.studio.pending_ui(ui, l, p) {
            return Ok(Outcome::Stay);
        }
        match self.step {
            0 => {
                egui::ScrollArea::vertical()
                    .show(ui, |ui| self.details(ui, l, root))
                    .inner?;
            }
            1 => {
                ui.label(l.t("Ligen und Pokal bearbeiten. Ein anderer Verbands-Code muss auch in den Verbandsdaten und Auslandsvereinen stimmen.|Edit leagues and cup. A changed association must match the coefficients and foreign clubs.|Modifica leghe e coppa. Verifica la federazione nei coefficienti e nei club esteri."));
                if let ui_data::DataAction::GoToCrest(i) =
                    ui_data::clubs_and_leagues_tab(ui, l, root, p, &mut self.data)?
                {
                    self.media.crest_slot = i;
                    self.media_tab = 0;
                    self.step = 3;
                }
            }
            2 => {
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.transfers,
                        true,
                        l.t("Transfers|Transfers|Trasferimenti"),
                    );
                    ui.selectable_value(
                        &mut self.transfers,
                        false,
                        l.t("Daten & CSV|Data & CSV|Dati e CSV"),
                    );
                });
                if self.transfers {
                    ui.small(l.t("Spieler auf einen anderen Spieler ziehen zum Tauschen oder auf eine freie Kaderfläche für einen Wechsel.|Drop onto a player to swap or onto free space in a squad to transfer.|Trascina su un giocatore per scambiarlo o in uno spazio libero per trasferirlo."));
                    let c = p.json("clubs.json")?;
                    egui::ScrollArea::vertical()
                        .id_salt("wizard_transfers")
                        .show(ui, |ui| {
                            self.studio.teams(ui, l, p, &c, &mut self.data.club)
                        })
                        .inner?;
                    return Ok(Outcome::Stay);
                }
                ui.horizontal_wrapped(|ui| {
                    for (i, key) in [
                        "Vereine|Clubs|Club",
                        "Kader|Squads|Rose",
                        "Trikots|Kits|Divise",
                        "International",
                        "Verbände|Associations|Federazioni",
                        "Vorjahr|Previous season|Stagione precedente",
                    ]
                    .iter()
                    .enumerate()
                    {
                        ui.selectable_value(&mut self.studio.csv_idx, i, l.t(key));
                    }
                });
                ui.separator();
                self.studio.csv_buttons(ui, l, d, root);
                ui.label(&self.studio.report);
                let clubs = p.json("clubs.json")?;
                let squads = p.json("squads.json")?;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for i in 0..64 {
                        ui.collapsing(
                            format!(
                                "#{i:02}   {:25} · {}",
                                text(&clubs[i]["name"]),
                                stats(&squads, i, p.start_year())
                            ),
                            |ui| {
                                for (j, x) in players(&squads, i).iter().enumerate() {
                                    ui.monospace(format!(
                                        "{j:02}   {:3}   {}",
                                        text(&x["position"]),
                                        text(&x["name"])
                                    ));
                                }
                            },
                        );
                    }
                });
            }
            3 => {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.media_tab, 0, l.t("Wappen|Crests|Stemmi"));
                    ui.selectable_value(
                        &mut self.media_tab,
                        1,
                        l.t("Trikots & Verbände|Kits & associations|Divise e federazioni"),
                    );
                });
                if self.media_tab == 0 {
                    let (action, status) =
                        ui_media::crests_tab(ui, l, p, &mut self.media, d, done)?;
                    if let Some(msg) = status {
                        self.status = msg
                    }
                    if let ui_media::MediaAction::BackToClub(i) = action {
                        self.data.kit_idx = i;
                        self.data.sub_tab_euro = 1;
                        self.media_tab = 1;
                    }
                } else if let ui_data::DataAction::GoToCrest(i) =
                    ui_data::europe_and_kits_tab(ui, l, p, &mut self.data)?
                {
                    self.media.crest_slot = i;
                    self.media_tab = 0;
                }
            }
            4 => {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.art_tab, 0, l.t("Stadien|Stadiums|Stadi"));
                    ui.selectable_value(
                        &mut self.art_tab,
                        1,
                        l.t("Flagge & Pokale|Flag & trophies|Bandiera e trofei"),
                    );
                });
                if self.art_tab == 0 {
                    if let Some(msg) = self.stadium.ui(ui, l, root, p, d, done, false)? {
                        self.status = msg
                    }
                } else {
                    egui::ScrollArea::vertical()
                        .show(ui, |ui| {
                            ui.add_enabled_ui(self.studio.job.is_none(), |ui| {
                                self.studio.presentation(ui, p, l, root, d)
                            })
                            .inner
                        })
                        .inner?;
                }
            }
            _ => {
                return egui::ScrollArea::vertical()
                    .show(ui, |ui| self.finish(ui, root, l))
                    .inner;
            }
        }
        Ok(Outcome::Stay)
    }

    pub fn run(
        &mut self,
        ctx: &egui::Context,
        root: &Path,
        l: Lang,
        d: &mut DialogManager,
        done: &mut Option<DialogResult>,
    ) -> Outcome {
        let mut result = Outcome::Stay;
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm = true;
        }
        if let Err(e) = self.studio.poll(ctx) {
            self.err = format!("{e:#}")
        }
        let busy = self.check.is_some() || self.studio.job.is_some();
        let incomplete = self.step == 0 && (self.id.is_empty() || self.name.trim().is_empty());
        let locked = self.season.is_some()
            || busy
            || incomplete
            || self.studio.pending.is_some()
            || d.is_open()
            || done.is_some();
        let start_step = self.step;
        let mut next = self.step;
        egui::TopBottomPanel::top("steps")
            .frame(theme::steel_plate_frame())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(if self.season.is_some() {
                        l.t("Saisonwechsel|New season|Cambio stagione")
                    } else {
                        l.t("Paket-Assistent|Package wizard|Creazione guidata")
                    });
                    ui.label(format!("{}  →  {}", self.source, self.name));
                    if busy {
                        ui.spinner();
                        ctx.request_repaint_after(std::time::Duration::from_millis(150));
                    }
                });
                if self.season.is_some() {
                    return;
                }
                ui.add_enabled_ui(!locked, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (i, key) in STEPS.iter().enumerate() {
                            ui.selectable_value(&mut next, i, format!("{}  {}", i + 1, l.t(key)));
                        }
                    })
                });
            });
        egui::TopBottomPanel::bottom("wizard_actions")
            .frame(theme::steel_plate_frame())
            .show(ctx, |ui| {
                if !self.err.is_empty() {
                    ui.colored_label(theme::HD_RED, &self.err);
                } else if self.step < 5 && !self.status.is_empty() {
                    ui.label(&self.status);
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!busy, egui::Button::new(l.t("Abbrechen|Cancel|Annulla")))
                        .clicked()
                    {
                        self.confirm = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.step < 5
                            && ui
                                .add_enabled(
                                    !locked,
                                    theme::primary_button(l.t("Weiter|Next|Avanti")),
                                )
                                .clicked()
                        {
                            next = self.step + 1
                        }
                        if self.step > 0
                            && ui
                                .add_enabled(
                                    !locked,
                                    egui::Button::new(l.t("Zurück|Back|Indietro")),
                                )
                                .clicked()
                        {
                            next = self.step - 1
                        }
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(theme::card_frame())
            .show(ctx, |ui| match self.body(ui, root, l, d, done) {
                Ok(v) => {
                    result = v;
                    if self.step == 0 && self.season.is_none() {
                        self.err.clear()
                    }
                }
                Err(e) => {
                    self.err = if incomplete {
                        String::new()
                    } else {
                        format!("{e:#}")
                    };
                    if self.step == 0 || next > self.step {
                        next = self.step;
                    }
                }
            });
        if self.step != start_step {
            next = self.step;
        }
        if next != start_step {
            self.step = next;
            self.err.clear();
            self.status.clear();
            self.checked = false;
            self.studio.cache.clear();
            self.media.previews.clear();
            self.stadium.loaded_pkg_id.clear();
        }
        if self.confirm {
            egui::Modal::new("discard_wizard".into()).show(ctx, |ui| {
                ui.heading(l.t("Entwurf verwerfen?|Discard draft?|Scartare la bozza?"));
                ui.horizontal(|ui| {
                    if ui
                        .button(l.t("Weiter bearbeiten|Keep editing|Continua"))
                        .clicked()
                    {
                        self.confirm = false
                    }
                    if ui.button(l.t("Verwerfen|Discard|Scarta")).clicked() {
                        result = Outcome::Discard
                    }
                });
            });
        }
        result
    }
}
