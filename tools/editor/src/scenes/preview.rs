use super::*;
use crate::hd::pixel2::clubs::PreviewPack;
#[derive(Default)]
pub(super) struct Preview {
    signature: Option<[Option<u32>; 4]>,
    teams: BTreeMap<usize, String>,
    kits: Vec<Option<scene_kits::ClubKits>>,
    pub pack: PreviewPack,
    grounds: BTreeMap<u8, String>,
    ground: Option<u8>,
    generic: bool,
    pub finals: bool,
    pub fill: Option<u8>,
    pub ghosts: Vec<egui::TextureHandle>,
}
impl Preview {
    pub fn sync(&mut self, pkg: Option<&Package>) -> bool {
        let keys = [
            "clubs.json",
            "foreign.json",
            "kits.json",
            pkg.and_then(|p| p.manifest["stadiums"].as_str())
                .unwrap_or(""),
        ];
        let sig = keys.map(|key| pkg?.entries.get(key).map(|v| crc32fast::hash(v)));
        if self.signature == Some(sig) {
            return false;
        }
        self.signature = Some(sig);
        self.teams.clear();
        self.ground = None;
        self.pack = pkg
            .and_then(|p| PreviewPack::read(crate::stadium_editor::stadium_data(p)?))
            .unwrap_or_default();
        self.grounds = self
            .pack
            .names()
            .filter(|(k, _)| *k < 200)
            .map(|(k, v)| (k, v.to_owned()))
            .collect();
        self.kits = pkg
            .and_then(|p| {
                scene_kits::parse_kits(std::str::from_utf8(p.entries.get("kits.json")?).ok()?).ok()
            })
            .unwrap_or_default();
        for key in &keys[..2] {
            if let Some(serde_json::Value::Array(a)) = pkg.and_then(|p| p.json(key).ok()) {
                for row in a {
                    if let (Some(i @ 0..=199), Some(name)) =
                        (row["slot"].as_u64(), row["name"].as_str())
                    {
                        self.teams.insert(i as usize, name.to_owned());
                    }
                }
            }
        }
        if self.teams.is_empty() {
            for i in 0..200 {
                self.teams.insert(i, format!("#{i}"));
            }
        }
        true
    }
    pub fn colours(&self, h: usize, a: usize) -> Option<[[u8; 3]; 12]> {
        if self.kits.is_empty() {
            return scene_kits::row_colours(h, a);
        }
        Some(scene_kits::pair_colours(
            self.kits.get(h)?.as_ref()?,
            self.kits.get(a)?.as_ref()?,
        ))
    }
    pub fn venue(&self, v: &mut Venue, h: usize) {
        v.final_match = self.finals && v.competition != Competition::Liga;
        v.generic_stands = self.generic && !v.final_match;
        v.club = self
            .ground
            .or(Some(h as u8))
            .filter(|k| !self.generic && !v.final_match && self.grounds.contains_key(k));
        if let Some(fill) = self.fill {
            v.fill = fill
        }
    }
    pub fn controls(&mut self, ui: &mut Ui, l: Lang, h: &mut usize, a: &mut usize, knockout: bool) {
        ui.horizontal_wrapped(|ui| {
            for (id, label, team) in [
                ("sc_home", l.t("Heim|Home|Casa"), &mut *h),
                ("sc_away", l.t("Gast|Away|Ospiti"), &mut *a),
            ] {
                ui.label(label);
                egui::ComboBox::from_id_salt(id)
                    .width(156.)
                    .selected_text(self.teams.get(team).map_or("–", String::as_str))
                    .show_ui(ui, |ui| {
                        for (&i, name) in &self.teams {
                            ui.selectable_value(team, i, format!("{i:03}  {name}"));
                        }
                    });
            }
            if ui.button("↔").clicked() {
                std::mem::swap(h, a)
            }
            let generic = l.t("Generisch|Generic|Generico");
            let auto = l.t("Heimstadion|Home ground|Stadio di casa");
            let name = self
                .grounds
                .get(&self.ground.unwrap_or(*h as u8))
                .map_or(generic, String::as_str);
            ui.label(l.t("Stadion|Ground|Stadio"));
            ui.add_enabled_ui(!knockout || !self.finals, |ui| {
                egui::ComboBox::from_id_salt("sc_ground")
                    .width(176.)
                    .selected_text(if self.generic { generic } else { name })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(!self.generic && self.ground.is_none(), auto)
                            .clicked()
                        {
                            self.generic = false;
                            self.ground = None
                        }
                        if ui.selectable_label(self.generic, generic).clicked() {
                            self.generic = true
                        }
                        for (&i, g) in &self.grounds {
                            if ui
                                .selectable_label(
                                    !self.generic && self.ground == Some(i),
                                    format!("{i:02}  {g}"),
                                )
                                .clicked()
                            {
                                self.generic = false;
                                self.ground = Some(i)
                            }
                        }
                    });
            });
            if knockout {
                ui.checkbox(&mut self.finals, l.t("Finale|Final|Finale"));
            }
            ui.add(
                egui::Slider::new(self.fill.get_or_insert(90), 0..=100)
                    .suffix("%")
                    .text(l.t("Belegung|Attendance|Pubblico")),
            );
            if self.colours(*h, *a).is_none() {
                ui.colored_label(
                    theme::HD_GOLD,
                    l.t("Standardtrikots|Default kits|Divise standard"),
                );
            }
        });
    }
}
