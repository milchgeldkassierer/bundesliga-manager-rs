//! Prepare a new starting season, never advance a save or mutate the source package.
use super::*;

const HEAD: [&str; 9] = [
    "season",
    "slot",
    "club",
    "rank",
    "wins",
    "draws",
    "losses",
    "goals_for",
    "goals_against",
];
#[derive(Clone)]
pub(super) struct Season {
    year: u16,
    names: Vec<String>,
    divisions: [String; 4],
    order: [Vec<usize>; 4],
    direct: [usize; 3],
    playoff: [bool; 3],
    promoted: [Option<bool>; 3],
    results: [Option<[u8; 5]>; 64],
    confirmed: [bool; 4],
    tab: usize,
}
impl Season {
    fn new(p: &Package) -> Result<Self> {
        let year = p.start_year();
        ensure!(
            year < 2099,
            "Letztes Startjahr / Last supported season / Ultima stagione 2099"
        );
        let v = p.json("competitions.json")?;
        let clubs = p.json("clubs.json")?;
        let names = (0..64)
            .map(|i| text(&clubs[i]["name"]).to_string())
            .collect();
        let leagues = &v["leagues"];
        let mut order: [Vec<usize>; 4] = Default::default();
        let mut direct = [0; 3];
        let mut playoff = [false; 3];
        let mut offset = 0;
        for i in 0..3 {
            let n = leagues[i]["teamCount"].as_u64().context("teamCount")? as usize;
            ensure!(matches!(n, 18 | 20), "teamCount");
            order[i] = (offset..offset + n).collect();
            offset += n;
            direct[i] = leagues[i]["directRelegation"]
                .as_u64()
                .context("directRelegation")? as usize;
            playoff[i] = leagues[i]["relegationPlayoff"]
                .as_bool()
                .context("relegationPlayoff")?;
        }
        order[3] = (offset..64).collect();
        for i in 0..4 {
            let need = |j: usize| direct[j].saturating_add(usize::from(playoff[j]));
            let up = if i > 0 { need(i - 1) } else { 0 };
            let down = if i < 3 { need(i) } else { 0 };
            ensure!(
                up.saturating_add(down) <= order[i].len(),
                "Liga {} · Auf-/Abstieg",
                i + 1
            );
        }
        let divisions = std::array::from_fn(|i| {
            if i == 3 {
                text(&v["pool"]["name"]).to_owned()
            } else {
                text(&leagues[i]["name"]).to_owned()
            }
        });
        Ok(Self {
            year,
            names,
            divisions,
            order,
            direct,
            playoff,
            promoted: [None; 3],
            results: [None; 64],
            confirmed: [false; 4],
            tab: 0,
        })
    }
    fn ready(&self) -> bool {
        self.confirmed.iter().all(|v| *v)
            && (0..3).all(|i| !self.playoff[i] || self.promoted[i].is_some())
    }
    fn destinations(&self) -> [Vec<usize>; 4] {
        let mut next: [Vec<usize>; 4] = Default::default();
        for (i, rows) in self.order.iter().enumerate() {
            let change = |j: usize| {
                self.direct[j] + usize::from(self.playoff[j] && self.promoted[j] == Some(true))
            };
            for (rank, &id) in rows.iter().enumerate() {
                let dst = if i > 0 && rank < change(i - 1) {
                    i - 1
                } else if i < 3 && rank >= rows.len() - change(i) {
                    i + 1
                } else {
                    i
                };
                next[dst].push(id);
            }
        }
        next
    }
    fn move_to(&mut self, t: usize, from: usize, to: usize) {
        if from == to {
            return;
        }
        let row = self.order[t].remove(from);
        self.order[t].insert(to, row);
        self.confirmed[t] = false;
        for j in t.saturating_sub(1)..=t.min(2) {
            self.promoted[j] = None
        }
    }
    fn export(&self) -> Result<Vec<u8>> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(vec![239, 187, 191]);
        w.write_record(HEAD)?;
        for rows in &self.order {
            for (i, &id) in rows.iter().enumerate() {
                let mut fields = vec![
                    self.year.to_string(),
                    id.to_string(),
                    self.names[id].clone(),
                    (i + 1).to_string(),
                ];
                for k in 0..5 {
                    fields.push(self.results[id].map_or_else(String::new, |v| v[k].to_string()));
                }
                w.write_record(fields)?;
            }
        }
        Ok(w.into_inner()?)
    }
    fn import(&mut self, bytes: &[u8]) -> Result<()> {
        let mut r = csv::ReaderBuilder::new()
            .delimiter(b';')
            .trim(csv::Trim::All)
            .from_reader(bytes);
        ensure!(r.headers()?.iter().eq(HEAD), "CSV · {}", HEAD.join(";"));
        let mut next = self.clone();
        let mut seen = [false; 64];
        for rows in &mut next.order {
            rows.fill(usize::MAX)
        }
        for (n, item) in r.records().enumerate() {
            let row = item?;
            let line = n + 2;
            let number = |k: usize| {
                row[k]
                    .parse::<usize>()
                    .with_context(|| format!("CSV {line} · {}", HEAD[k]))
            };
            let id = number(1)?;
            ensure!(
                number(0)? == self.year as usize
                    && id < 64
                    && !seen[id]
                    && row[2].trim() == self.names[id].trim(),
                "CSV {line} · season / slot / club"
            );
            seen[id] = true;
            let tier = self
                .order
                .iter()
                .position(|v| v.contains(&id))
                .context("slot")?;
            let rank = number(3)?;
            let rows = &mut next.order[tier];
            ensure!(
                (1..=rows.len()).contains(&rank) && rows[rank - 1] == usize::MAX,
                "CSV {line} · rank {rank}"
            );
            rows[rank - 1] = id;
            next.results[id] = if row.iter().skip(4).all(str::is_empty) {
                None
            } else {
                let mut result = [0u8; 5];
                for (j, v) in result.iter_mut().enumerate() {
                    *v = u8::try_from(number(4 + j)?)
                        .with_context(|| format!("CSV {line} · {}", HEAD[4 + j]))?
                }
                let [w, d, l, _, _] = result.map(usize::from);
                ensure!(
                    2 * w + d <= 255
                        && 2 * l + d <= 255
                        && (tier == 3 || w + d + l == 2 * (rows.len() - 1)),
                    "CSV {line} · wins / draws / losses"
                );
                Some(result)
            };
        }
        ensure!(seen.iter().all(|v| *v), "CSV · 64 Vereine / clubs / club");
        next.confirmed = [false; 4];
        next.promoted = [None; 3];
        next.tab = 0;
        *self = next;
        Ok(())
    }
    pub(super) fn apply(&self, source: &Package) -> Result<Package> {
        ensure!(
            self.ready() && source.start_year() == self.year,
            "Tabellen und Relegation prüfen / Check tables and playoffs / Verifica classifiche e spareggi"
        );
        let mut p = source.clone();
        let mut comp = p.json("competitions.json")?;
        comp["startYear"] = json!(self.year + 1);
        let mut clubs = p.json("clubs.json")?;
        for (i, rows) in self.order.iter().enumerate() {
            for (rank, &id) in rows.iter().enumerate() {
                let c = &mut clubs[id];
                ensure!(c["name"] == self.names[id], "Slot {id}");
                c["table_league"] = if i < 3 {
                    comp["leagues"][i]["id"].clone()
                } else {
                    comp["pool"]["id"].clone()
                };
                if let Some([w, d, l, g, a]) = self.results[id] {
                    for key in ["previousPoints", "previousGoals", "previousRank"] {
                        c.as_object_mut().context("club")?.remove(key);
                    }
                    c["previousTable"] = json!({"wins":w,"draws":d,"losses":l,"goals_for":g,"goals_against":a,"rank":rank+1});
                } else if c.get("previousPoints").is_some() {
                    c["previousRank"] = json!(rank + 1);
                } else {
                    c["previousTable"]["rank"] = json!(rank + 1);
                }
            }
        }
        let mut squads = p.json("squads.json")?;
        for team in array(&mut squads)? {
            for player in array(&mut team["players"])? {
                if let Some(age) = player["age"].as_u64() {
                    ensure!(
                        (15..55).contains(&age),
                        "{} · age {age} → max. 55",
                        text(&player["name"])
                    );
                    player["age"] = json!(age + 1);
                }
            }
        }
        p.set_json("competitions.json", &comp)?;
        p.set_json("clubs.json", &clubs)?;
        p.set_json("squads.json", &squads)?;
        let order: Vec<_> = self.destinations().into_iter().flatten().collect();
        reorder(
            &mut p,
            &order.try_into().map_err(|_| anyhow::anyhow!("64 clubs"))?,
        )?;
        p.validate()?;
        Ok(p)
    }

    pub(super) fn screen(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        d: &mut DialogManager,
        done: &mut Option<DialogResult>,
    ) -> Result<bool> {
        if let Some(res) = done.take() {
            match &res.kind {
                DialogKind::PickFile { tag, .. } if tag == "standings_in" => {
                    self.import(&fs::read(res.path)?)?
                }
                DialogKind::SaveFile { tag } if tag == "standings_out" => {
                    fs::write(res.path, self.export()?)?
                }
                _ => *done = Some(res),
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!(
                "{} / {:02}   →   {} / {:02}",
                self.year,
                (self.year + 1) % 100,
                self.year + 1,
                (self.year + 2) % 100
            ));
            if ui
                .button(l.t("CSV-Vorlage speichern|Save CSV template|Salva modello CSV"))
                .clicked()
            {
                d.save_file(
                    "standings_out",
                    format!("standings-{}.csv", self.year),
                    None,
                );
            }
            if ui
                .button(l.t("Abschlusstabelle einlesen|Import final table|Importa classifica"))
                .clicked()
            {
                d.open_file("standings_in", &["csv"], None);
            }
        });
        ui.label(l.t("Startreihenfolge prüfen und je Liga bestätigen. Im Pool stehen die Aufsteiger oben.|Check and confirm the order per division. Put promoted pool clubs first.|Verifica e conferma ogni classifica. Metti le promosse in cima al gruppo."));
        let missing = self.results.iter().filter(|v| v.is_none()).count();
        if missing > 0 {
            ui.colored_label(theme::HD_GOLD,format!("{missing} / 64 · {}",l.t("Ohne CSV-Bilanz bleiben bisherige Ergebnisse und Tore erhalten.|Without CSV statistics, prior records and goals are retained.|Senza statistiche CSV restano risultati e gol precedenti.")));
        }
        ui.horizontal_wrapped(|ui| {
            for i in 0..4 {
                ui.selectable_value(
                    &mut self.tab,
                    i,
                    format!(
                        "{} {}",
                        if self.confirmed[i] { "✓" } else { "·" },
                        self.divisions[i]
                    ),
                );
            }
            ui.selectable_value(
                &mut self.tab,
                4,
                l.t("Relegation & Vorschau|Playoffs & preview|Spareggi e anteprima"),
            );
        });
        ui.separator();
        let mut apply = false;
        if self.tab < 4 {
            let t = self.tab;
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(
                    &mut self.confirmed[t],
                    l.t("Reihenfolge geprüft|Order verified|Ordine verificato"),
                );
                if ui.button(l.t("Weiter|Next|Avanti")).clicked() {
                    self.tab += 1
                }
            });
            let mut action = None;
            egui::ScrollArea::vertical()
                .id_salt(("season", t))
                .show(ui, |ui| {
                    egui::Grid::new(("standings", t))
                        .striped(true)
                        .spacing([12., 6.])
                        .show(ui, |ui| {
                            for (i, &id) in self.order[t].iter().enumerate() {
                                let bottom = self.order[t].len() - 1 - i;
                                let (mark, color) = if t > 0 && i < self.direct[t - 1] {
                                    ("↑", theme::HD_GREEN)
                                } else if t < 3 && bottom < self.direct[t] {
                                    ("↓", theme::HD_RED)
                                } else if (t > 0 && self.playoff[t - 1] && i == self.direct[t - 1])
                                    || (t < 3 && self.playoff[t] && bottom == self.direct[t])
                                {
                                    ("R", theme::HD_GOLD)
                                } else {
                                    ("", theme::TEXT_MUTED)
                                };
                                ui.monospace(format!("{:02}", i + 1));
                                ui.colored_label(color, mark);
                                ui.strong(&self.names[id]);
                                if ui.add_enabled(i > 0, egui::Button::new("↑")).clicked() {
                                    action = Some((i, i - 1))
                                }
                                if ui.add_enabled(bottom > 0, egui::Button::new("↓")).clicked() {
                                    action = Some((i, i + 1))
                                }
                                egui::ComboBox::from_id_salt(("place", id))
                                    .width(52.)
                                    .selected_text(format!("→ {}", i + 1))
                                    .show_ui(ui, |ui| {
                                        for j in 0..self.order[t].len() {
                                            if ui
                                                .selectable_label(i == j, (j + 1).to_string())
                                                .clicked()
                                            {
                                                action = Some((i, j))
                                            }
                                        }
                                    });
                                if let Some([w, d, l, g, a]) = self.results[id] {
                                    ui.monospace(format!("{w} / {d} / {l}     {g}:{a}"));
                                }
                                ui.end_row();
                            }
                        });
                });
            if let Some((a, b)) = action {
                self.move_to(t, a, b)
            }
        } else {
            for i in 0..3 {
                if !self.playoff[i] {
                    continue;
                }
                let rows = &self.order[i];
                let high = rows[rows.len() - 1 - self.direct[i]];
                let low = self.order[i + 1][self.direct[i]];
                ui.horizontal_wrapped(|ui| {
                    ui.strong(l.t("Sieger|Winner|Vincitore"));
                    ui.selectable_value(&mut self.promoted[i], Some(false), &self.names[high]);
                    ui.selectable_value(&mut self.promoted[i], Some(true), &self.names[low]);
                });
            }
            ui.horizontal_wrapped(|ui|{
                apply=ui.add_enabled(self.ready(),theme::primary_button(l.t("Saisonentwurf erstellen|Create season draft|Crea bozza stagione"))).clicked();
                if !self.ready(){ui.label(l.t("Alle Tabellen bestätigen und Sieger wählen.|Confirm all tables and choose winners.|Conferma le classifiche e scegli i vincitori."));}
            });
            ui.small(l.t("Neues Paket mit Alter zum 1. Juli. Transfers im nächsten Schritt. Die Vorlage bleibt unverändert.|New package with ages on July 1. Transfers follow. The source remains unchanged.|Nuovo pacchetto con età al 1° luglio. Seguono i trasferimenti. Il modello resta invariato."));
            let next = self.destinations();
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.columns(4, |cols| {
                    for (t, col) in cols.iter_mut().enumerate() {
                        col.strong(format!("{} ({})", self.divisions[t], next[t].len()));
                        for &id in &next[t] {
                            let src = self.order.iter().position(|v| v.contains(&id)).unwrap();
                            if src > t {
                                col.colored_label(theme::HD_GREEN, format!("↑ {}", self.names[id]));
                            } else if src < t {
                                col.colored_label(theme::HD_RED, format!("↓ {}", self.names[id]));
                            } else {
                                col.label(&self.names[id]);
                            }
                        }
                    }
                });
            });
        }
        Ok(apply)
    }
}
impl Wizard {
    pub fn next_season(template: &Package) -> Result<Self> {
        let mut w = Self::new(template)?;
        let plan = Season::new(&w.draft)?;
        let from = plan.year;
        let y = from + 1;
        let previous = format!("{:02}-{:02}", from % 100, y % 100);
        let suffix = format!("{:02}-{:02}", y % 100, (y + 1) % 100);
        let stem = template
            .name()
            .trim_end_matches(&previous)
            .trim_end_matches(&from.to_string())
            .trim_end();
        w.name = format!("{stem} {suffix}");
        let prefix = if template.id() == "mod2026" {
            "bundesliga"
        } else {
            template
                .id()
                .trim_end_matches(&previous)
                .trim_end_matches(&from.to_string())
                .trim_end_matches('-')
        };
        w.id = format!("{prefix}-{suffix}");
        w.desc = ["de", "en", "it"].map(|lang| {
            template.manifest["description"][lang]
                .as_str()
                .unwrap_or("")
                .replace(
                    &format!("{from}/{:02}", y % 100),
                    &format!("{y}/{:02}", (y + 1) % 100),
                )
                .replace(&previous, &suffix)
        });
        w.season = Some(plan);
        Ok(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn template(name: &str) -> Result<Package> {
        Package::open(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../data/packages")
                .join(format!("{name}.bmpdata")),
        )
    }
    #[test]
    fn rollover_all_packages() -> Result<()> {
        for name in [
            "bundesliga-26-27",
            "england-2026",
            "italien-2026",
            "frankreich-2026",
            "spanien-2026",
        ] {
            let original = template(name)?;
            let mut w = Wizard::next_season(&original)?;
            let mut plan = w.season.take().unwrap();
            let export = plan.export()?;
            plan.import(&export)?;
            assert!(!plan.ready());
            let mut squads = w.draft.json("squads.json")?;
            let dated = name == "bundesliga-26-27";
            if dated {
                squads[1]["players"][0]["birth_date"] = json!("2000-07-02");
            } else {
                squads[1]["players"][0]["age"] = json!(30);
            }
            w.draft.set_json("squads.json", &squads)?;
            plan.move_to(0, 1, 0);
            let final_rows = plan.export()?;
            plan.import(&final_rows)?;
            plan.confirmed = [true; 4];
            if plan.playoff[0] {
                assert!(!plan.ready());
            }
            plan.promoted = [Some(true), Some(false), None];
            let next = plan.destinations();
            for i in 0..4 {
                assert_eq!(next[i].len(), plan.order[i].len());
            }
            assert!(
                next[0].contains(&plan.order[1][plan.direct[0] + usize::from(plan.playoff[0]) - 1])
            );
            assert!(next[1].contains(&plan.order[0][plan.order[0].len() - 1]));
            assert!(next[2].contains(&plan.order[3][0]));
            w.draft = plan.apply(&w.draft)?;
            let temp = tempfile::tempdir()?;
            w.identify(temp.path())?;
            assert_eq!(original.start_year(), 2026);
            assert_eq!(w.draft.start_year(), 2027);
            if !dated {
                assert_eq!(w.draft.json("squads.json")?[0]["players"][0]["age"], 31);
            }
            assert_eq!(w.draft.json("clubs.json")?[0]["name"], plan.names[1]);
            assert_eq!(
                w.draft.json("kits.json")?[0]["home"],
                original.json("kits.json")?[1]["home"]
            );
            assert_eq!(
                read_package_crest(&w.draft, 0)?.1,
                read_package_crest(&original, 1)?.1
            );
            if let Some(arch) = StadiumArchive::from_package(&original)? {
                let new = StadiumArchive::from_package(&w.draft)?.unwrap();
                assert_eq!(
                    new.info
                        .clubs
                        .iter()
                        .find(|c| c.club_id == 0)
                        .unwrap()
                        .venue_id,
                    arch.info
                        .clubs
                        .iter()
                        .find(|c| c.club_id == 1)
                        .unwrap()
                        .venue_id
                );
            }
            if let Some(dir) = std::env::var_os("BMP_EDITOR_TEST_ROOT") {
                let (out, _) = sandbox(Path::new(&dir), &w.draft, false, None)?;
                let checked: Value =
                    serde_json::from_str(out.strip_prefix("OK · ").unwrap().trim())?;
                assert_eq!(checked["startYear"], 2027);
                assert_eq!(checked["age0"], if dated { 26 } else { 31 });
            }
            let again = Wizard::next_season(&w.draft)?;
            assert!(again.name.ends_with("28-29"));
            assert!(again.id.ends_with("28-29"));
        }
        Ok(())
    }
    #[test]
    fn season_ui_all_languages() -> Result<()> {
        let p = template("bundesliga-26-27")?;
        let root = tempfile::tempdir()?;
        let mut w = Wizard::next_season(&p)?;
        let ctx = egui::Context::default();
        theme::apply_theme(&ctx);
        let mut d = DialogManager::default();
        for l in [Lang::DE, Lang::EN, Lang::IT] {
            for tab in 0..5 {
                w.season.as_mut().unwrap().tab = tab;
                let _ = ctx.run(Default::default(), |ctx| {
                    assert!(matches!(
                        w.run(ctx, root.path(), l, &mut d, &mut None),
                        Outcome::Stay
                    ));
                });
                assert!(w.err.is_empty(), "{}", w.err);
            }
        }
        let mut plan = w.season.take().unwrap();
        plan.confirmed = [true; 4];
        plan.promoted = [Some(false), Some(true), None];
        w.draft = plan.apply(&p)?;
        w.identify(root.path())?;
        w.step = 2;
        w.transfers = true;
        let _ = ctx.run(Default::default(), |ctx| {
            w.run(ctx, root.path(), Lang::DE, &mut d, &mut None);
        });
        assert!(w.err.is_empty(), "{}", w.err);
        assert!(root.path().read_dir()?.next().is_none());
        Ok(())
    }
    #[test]
    fn season_csv_and_playoffs() -> Result<()> {
        let p = template("bundesliga-26-27")?;
        let mut plan = Season::new(&p)?;
        let csv = String::from_utf8(plan.export()?)?;
        let invalid = csv.replacen(";2;;;;;", ";1;;;;;", 1);
        assert!(plan.import(invalid.as_bytes()).is_err());
        assert_eq!(plan.export()?, csv.as_bytes());
        let valid = csv.replacen(";1;;;;;", ";1;22;6;6;80;36", 1);
        plan.import(valid.as_bytes())?;
        plan.confirmed = [true; 4];
        plan.promoted = [Some(true), Some(false), None];
        let q = plan.apply(&p)?;
        assert_eq!(q.json("clubs.json")?[0]["previousTable"]["goals_for"], 80);
        plan.move_to(1, 1, 2);
        assert_eq!(plan.promoted, [None; 3]);
        assert!(!plan.ready());
        assert_eq!(age_from_birth_date("2000-07-02", 2027), Some(26));
        assert_eq!(age_from_birth_date("2000-07-01", 2027), Some(27));
        Ok(())
    }
}
