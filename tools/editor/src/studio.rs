use crate::{
    assets_io::*,
    dialogs::{DialogKind, DialogManager, DialogResult},
    i18n::Lang,
    packages::*,
    stadium_editor::*,
};
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Color32, Ui};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};
type Files = BTreeMap<String, Vec<u8>>;
#[derive(Default)]
struct Snapshot {
    files: Files,
    meta: Value,
    structural: bool,
}
impl Snapshot {
    fn from(p: &Package) -> Self {
        Self {
            files: p.entries.clone(),
            meta: p.manifest.clone(),
            structural: p.structural_change,
        }
    }
    fn matches(&self, p: &Package) -> bool {
        self.meta == p.manifest && self.files == p.entries && self.structural == p.structural_change
    }
    fn apply(self, p: &mut Package) {
        p.entries = self.files;
        p.manifest = self.meta;
        p.structural_change = self.structural;
        p.dirty = true;
    }
}
#[derive(Default)]
pub struct Studio {
    base: Snapshot,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    pub page: usize,
    right: usize,
    search: String,
    selected: Option<(usize, usize)>,
    shortlist: Vec<(usize, Value)>,
    job: Option<std::thread::JoinHandle<Result<(String, Option<image::RgbaImage>)>>>,
    classic: bool,
    night: bool,
    wide: bool,
    mode: usize,
    language: usize,
    cache: BTreeMap<String, egui::TextureHandle>,
    pending: Option<(Snapshot, String)>,
    csv_idx: usize,
    report: String,
    notes: Vec<(usize, String)>,
    pub reset: bool,
}
impl Studio {
    pub fn start(&mut self, p: &Package) {
        *self = Self {
            base: Snapshot::from(p),
            right: 1,
            ..Default::default()
        }
    }
    pub fn track(&mut self, p: &Package) {
        if !p.dirty || self.base.matches(p) {
            return;
        }
        self.reset |= self.base.files.get("Stadien.zip") != p.entries.get("Stadien.zip")
            || self.base.files.get("Wappen.zip") != p.entries.get("Wappen.zip");
        if self.base.files.get("squads.json") != p.entries.get("squads.json") {
            self.selected = None;
        }
        self.cache.clear();
        self.notes.clear();
        self.pending = None;
        self.redo.clear();
        self.undo
            .push(std::mem::replace(&mut self.base, Snapshot::from(p)));
        let size = p.entries.values().map(Vec::len).sum::<usize>().max(1);
        while self.undo.len() > (96_000_000 / size).clamp(1, 20) {
            self.undo.remove(0);
        }
    }
    fn navigate(&mut self, p: &mut Package, back: bool) {
        let (src, dst) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(s) = src.pop() {
            dst.push(Snapshot::from(p));
            s.apply(p);
            self.base = Snapshot::from(p);
            self.invalidate()
        }
    }
    fn invalidate(&mut self) {
        self.cache.clear();
        self.notes.clear();
        self.pending = None;
        self.selected = None;
        self.reset = true
    }
    pub fn toolbar(&mut self, ui: &mut Ui, p: &mut Package, l: Lang) {
        let keys = !ui.ctx().wants_keyboard_input() && !ui.ctx().memory(|m| m.any_popup_open());
        for back in [true, false] {
            let (key, label, ok) = if back {
                (egui::Key::Z, "Zurück|Undo|Annulla", !self.undo.is_empty())
            } else {
                (
                    egui::Key::Y,
                    "Wiederholen|Redo|Ripeti",
                    !self.redo.is_empty(),
                )
            };
            if ui.add_enabled(ok, egui::Button::new(l.t(label))).clicked()
                || (keys && ok && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key)))
            {
                self.navigate(p, back)
            }
        }
        ui.label(format!(
            "Data {} · BMP2026 ≥ {}",
            p.manifest["dataFormatVersion"]
                .as_str()
                .unwrap_or(crate::compat::FORMAT),
            p.manifest["minBmpVersion"]
                .as_str()
                .unwrap_or(crate::compat::BASE)
        ));
    }
}
fn array(v: &mut Value) -> Result<&mut Vec<Value>> {
    v.as_array_mut().context("Array fehlt")
}
pub fn swap(p: &mut Package, a: usize, b: usize) -> Result<()> {
    ensure!(a < 64 && b < 64, "Slot");
    if a == b {
        return Ok(());
    }
    let mut order = std::array::from_fn(|i| i);
    order.swap(a, b);
    reorder(p, &order)
}

// order[new slot] = previous slot. Move every linked resource exactly once.
fn reorder(p: &mut Package, order: &[usize; 64]) -> Result<()> {
    let mut dest = [usize::MAX; 64];
    for (new, &old) in order.iter().enumerate() {
        ensure!(
            old < 64 && dest[old] == usize::MAX,
            "Ungültige Vereinsreihenfolge"
        );
        dest[old] = new;
    }
    let mut q = p.clone();
    for key in ["clubs.json", "squads.json", "kits.json", "strength.json"] {
        if key == "strength.json" && !q.entries.contains_key(key) {
            continue;
        }
        let mut v = q.json(key)?;
        let rows = array(&mut v)?;
        ensure!(rows.len() >= 64, "{key}");
        let mut old: Vec<_> = rows[..64].iter_mut().map(Value::take).collect();
        for (i, &j) in order.iter().enumerate() {
            rows[i] = old[j].take();
            if key != "strength.json" {
                ensure!(rows[i].is_object(), "{key}");
                rows[i]["slot"] = json!(i);
                if key == "clubs.json" {
                    rows[i]["crest"] = json!(80 + i);
                    rows[i].as_object_mut().unwrap().remove("league");
                }
            }
        }
        q.set_json(key, &v)?;
    }
    if p.manifest["source"] == "classic" {
        for ext in ["png", "vga"] {
            let old: Vec<_> = (80..144)
                .map(|id| q.entries.remove(&format!("crests/{id}.{ext}")))
                .collect();
            for (i, file) in old.into_iter().enumerate() {
                if let Some(bytes) = file {
                    q.entries
                        .insert(format!("crests/{}.{ext}", 80 + dest[i]), bytes);
                }
            }
        }
    } else {
        let mut files = read_zip_entries(q.entries.get("Wappen.zip").context("Wappen.zip")?)?;
        let mut info: Value = serde_json::from_slice(files.get("info.json").context("info.json")?)?;
        let rows = array(&mut info["clubs"])?;
        let mut moves = Vec::new();
        let mut seen = [false; 64];
        for r in rows.iter_mut() {
            let old = r["id"].as_u64().context("Wappen-ID")? as usize;
            if old >= 64 {
                continue;
            }
            ensure!(!seen[old], "Wappen-ID {old}");
            seen[old] = true;
            let j = dest[old];
            if j == old {
                continue;
            }
            let from = r["file"].as_str().context("file")?;
            let to = format!(
                "clubs/{j:03}.{}",
                from.rsplit_once('.').context("extension")?.1
            );
            moves.push((to.clone(), files.remove(from).context("Wappen")?));
            r["id"] = json!(j);
            r["file"] = json!(to);
        }
        ensure!(seen.iter().all(|v| *v), "Wappen fehlen");
        rows.sort_by_key(|r| r["id"].as_u64());
        files.extend(moves);
        files.insert("info.json".into(), serde_json::to_vec(&info)?);
        q.entries
            .insert("Wappen.zip".into(), write_zip_bytes(&files)?);
    }
    if let Some(raw) = q.manifest["stadiums"]
        .as_str()
        .and_then(|k| q.entries.get_mut(k))
    {
        let mut files = read_zip_entries(raw)?;
        let mut info: Value = serde_json::from_slice(files.get("info.json").context("info.json")?)?;
        for r in array(&mut info["clubs"])? {
            if let Some(id @ 0..=63) = r["club_id"].as_u64() {
                r["club_id"] = json!(dest[id as usize]);
            }
        }
        files.insert("info.json".into(), serde_json::to_vec(&info)?);
        *raw = write_zip_bytes(&files)?;
    }
    q.structural_change = true;
    *p = q;
    Ok(())
}

mod tables;
#[cfg(test)]
mod tests;
pub mod wizard;
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("-")
}
fn players(s: &Value, i: usize) -> &[Value] {
    s[i]["players"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}
fn stats(s: &Value, i: usize, year: u16) -> String {
    let ps = players(s, i);
    let avg = |v: Vec<u32>| {
        if v.is_empty() {
            "–".into()
        } else {
            format!("{:.1}", v.iter().sum::<u32>() as f32 / v.len() as f32)
        }
    };
    let age = avg(ps
        .iter()
        .filter_map(|p| {
            p["age"]
                .as_u64()
                .map(|n| n as u32)
                .or_else(|| age_from_birth_date(text(&p["birth_date"]), year).map(u32::from))
        })
        .collect());
    let skill = avg(ps
        .iter()
        .filter_map(|p| {
            p["market_value_eur"]
                .as_u64()
                .map(|n| market_value_to_skill(n as u32) as u32)
        })
        .collect());
    format!("{}/20  ·  Ø Age {age}  ·  Ø Skill ≈ {skill}", ps.len())
}
fn transfer(
    s: &mut Value,
    (from, idx): (usize, usize),
    to: usize,
    target: Option<usize>,
) -> Result<()> {
    ensure!(
        from != to && idx < players(s, from).len() && to < 64,
        "Transfer"
    );
    if let Some(j) = target {
        ensure!(j < players(s, to).len(), "Index");
        let tmp = s[from]["players"][idx].take();
        s[from]["players"][idx] = s[to]["players"][j].take();
        s[to]["players"][j] = tmp;
    } else {
        ensure!(players(s, to).len() < 20, "Max. 20");
        ensure!(s[to]["players"].is_array(), "players");
        let moved = array(&mut s[from]["players"])?.remove(idx);
        array(&mut s[to]["players"])?.push(moved);
    }
    Ok(())
}
fn color(s: &str) -> Color32 {
    Color32::from_hex(&format!("#{s}")).unwrap_or(Color32::GRAY)
}
fn audit(p: &Package, l: Lang) -> Result<Vec<(usize, String)>> {
    let mut out = vec![];
    if let Err(e) = p.validate() {
        out.push((64, format!("! {e}")))
    }
    let s = p.json("squads.json")?;
    let k = p.json("kits.json")?;
    let c = p.json("clubs.json")?;
    let stadium = StadiumArchive::from_package(p)?;
    let mut names = BTreeMap::new();
    let crests = p
        .entries
        .get("Wappen.zip")
        .map(|raw| read_zip_entries(raw))
        .transpose()?;
    for i in 0..64 {
        let mut note = |msg: &str| out.push((i, format!("{} · {msg}", text(&c[i]["name"]))));
        if !valid_bmp_text(text(&c[i]["name"]), 22) {
            note("! name / CP437")
        }
        if let Some(files) = &crests {
            if !["svg", "png"]
                .iter()
                .any(|e| files.contains_key(&format!("clubs/{i:03}.{e}")))
            {
                note("! Wappen / crest")
            }
        }
        if !players(&s, i).iter().any(|x| x["position"] == "TW") {
            note(l.t("Kein Torwart|No goalkeeper|Nessun portiere"))
        }
        for x in players(&s, i) {
            let name = text(&x["name"]);
            if !valid_bmp_text(name, 25) {
                note(&format!("! CP437 {name}"))
            }
            if let Some(b) = x["birth_date"].as_str().filter(|v| !v.is_empty())
                && let Some(other) = names.insert((name.to_uppercase(), b), i)
            {
                note(&format!(
                    "{}? {name} · {}",
                    l.t("Doppelt|Duplicate|Duplicato"),
                    text(&c[other]["name"])
                ))
            }
        }
        let rgb = |side: &str| color(text(&k[i][side]["shirt"])).to_array();
        if rgb("home")
            .iter()
            .zip(rgb("away"))
            .map(|(x, y)| x.abs_diff(y) as u16)
            .sum::<u16>()
            < 65
        {
            note(l.t("Ähnliche Trikots|Similar shirts|Maglie simili"))
        }
        if !stadium
            .as_ref()
            .is_some_and(|a| a.info.clubs.iter().any(|r| r.club_id as usize == i))
        {
            note(l.t("Standardstadion|Generic stadium|Stadio generico"))
        }
    }
    for key in ["de", "en", "it"] {
        if p.manifest["description"][key]
            .as_str()
            .unwrap_or("")
            .trim()
            .is_empty()
        {
            out.push((64, format!("description · {key}?")))
        }
    }
    Ok(out)
}
fn sandbox(
    root: &Path,
    p: &Package,
    play: bool,
    card: Option<(u8, String, bool)>,
) -> Result<(String, Option<image::RgbaImage>)> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    fn copy(a: &Path, b: &Path) -> Result<()> {
        fs::create_dir_all(b)?;
        for e in fs::read_dir(a)? {
            let e = e?;
            let dest = b.join(e.file_name());
            if e.file_type()?.is_dir() {
                copy(&e.path(), &dest)?
            } else if e.file_type()?.is_file() {
                fs::copy(e.path(), dest)?;
            }
        }
        Ok(())
    }
    for path in ["assets/HD", "assets/General", "data/texts"] {
        copy(&root.join(path), &dir.join(path))?
    }
    #[cfg(test)]
    let binaries = root;
    #[cfg(not(test))]
    let exe = std::env::current_exe()?;
    #[cfg(not(test))]
    let binaries = exe.parent().context("BMP2026Eddi")?;
    for file in ["bmp2026.exe", "SDL2.dll"] {
        fs::copy(binaries.join(file), dir.join(file))
            .with_context(|| binaries.join(file).display().to_string())?;
    }
    let mut q = p.clone();
    q.manifest["enabled"] = json!(true);
    q.write_copy(
        &dir.join("data/packages")
            .join(format!("{}.bmpdata", p.id())),
        p.id(),
        p.name(),
    )?;
    let mut cmd = std::process::Command::new(dir.join("bmp2026.exe"));
    cmd.current_dir(dir)
        .args([if play { "poc-run" } else { "poc-check" }, p.id()]);
    if let Some((m, t, w)) = &card {
        cmd.arg("--card")
            .arg(m.to_string())
            .arg(t)
            .arg(if *w { "wide" } else { "normal" });
    }
    let r = cmd.output()?;
    ensure!(
        r.status.success(),
        "{} {}",
        r.status,
        String::from_utf8_lossy(&r.stderr)
    );
    Ok((
        format!("OK · {}", String::from_utf8_lossy(&r.stdout)),
        if card.is_some() {
            Some(image::open(dir.join("editor-card.png"))?.into_rgba8())
        } else {
            None
        },
    ))
}
impl Studio {
    fn teams(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        p: &mut Package,
        c: &Value,
        club: &mut usize,
    ) -> Result<()> {
        let mut s = p.json("squads.json")?;
        ui.horizontal(|ui| {
            ui.label(l.t("Spielersuche|Find player|Cerca giocatore"));
            ui.text_edit_singleline(&mut self.search);
        });
        if let Some((i, j)) = self.selected {
            if let Some(player) = players(&s, i).get(j) {
                ui.horizontal(|ui| {
                    ui.strong(format!(
                        "{} · {}",
                        text(&c[i]["name"]),
                        text(&player["name"])
                    ));
                    if ui
                        .button(l.t("Vormerken|Shortlist|Aggiungi alla lista"))
                        .clicked()
                        && !self.shortlist.iter().any(|(a, v)| *a == i && v == player)
                    {
                        self.shortlist.push((i, player.clone()));
                    }
                    if ui.button("×").clicked() {
                        self.selected = None;
                    }
                });
            } else {
                self.selected = None
            }
        }
        self.shortlist.retain(|(i, x)| players(&s, *i).contains(x));
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            for (idx, (i, x)) in self.shortlist.iter().enumerate() {
                if ui.button(text(&x["name"])).clicked() {
                    *club = *i;
                    self.selected = players(&s, *i).iter().position(|v| v == x).map(|j| (*i, j));
                }
                if ui.small_button("×").clicked() {
                    remove = Some(idx)
                }
            }
        });
        if let Some(j) = remove {
            self.shortlist.remove(j);
        }
        if !self.search.trim().is_empty() {
            let query = self.search.to_lowercase();
            egui::ScrollArea::vertical()
                .max_height(105.)
                .id_salt("find")
                .show(ui, |ui| {
                    for i in 0..64 {
                        for (j, x) in players(&s, i).iter().enumerate() {
                            if text(&x["name"]).to_lowercase().contains(&query)
                                && ui
                                    .button(format!(
                                        "{} · {}",
                                        text(&x["name"]),
                                        text(&c[i]["name"])
                                    ))
                                    .clicked()
                            {
                                *club = i;
                                self.selected = Some((i, j))
                            }
                        }
                    }
                });
        }
        if *club == self.right {
            self.right = (*club + 1) % 64
        }
        let mut action = None;
        ui.columns(2, |cols| {
            for (side, ui) in cols.iter_mut().enumerate() {
                let id = if side == 0 {
                    &mut *club
                } else {
                    &mut self.right
                };
                choose(ui, c, id, side);
                let i = *id;
                ui.label(stats(&s, i, p.start_year()));
                let target =
                    ui.dnd_drop_zone::<(usize, usize), _>(egui::Frame::group(ui.style()), |ui| {
                        ui.set_min_width((ui.available_width() - 5.).max(60.));
                        for (j, x) in players(&s, i).iter().enumerate() {
                            ui.horizontal(|ui| {
                                let resp = ui.add(
                                    egui::Button::new(format!(
                                        "{:3}  {}",
                                        text(&x["position"]),
                                        text(&x["name"])
                                    ))
                                    .selected(self.selected == Some((i, j)))
                                    .sense(egui::Sense::click_and_drag()),
                                );
                                resp.dnd_set_drag_payload((i, j));
                                if resp.clicked() {
                                    self.selected = Some((i, j))
                                }
                                if let Some(src) = self.selected.filter(|src| src.0 != i)
                                    && ui
                                        .small_button("⇄")
                                        .on_hover_text(l.t("Tauschen|Swap|Scambia"))
                                        .clicked()
                                {
                                    action = Some((src, i, Some(j)))
                                }
                            });
                        }
                        if let Some(src) = self.selected.filter(|src| src.0 != i)
                            && ui
                                .add_enabled(
                                    players(&s, i).len() < 20,
                                    egui::Button::new(
                                        l.t("Hierher wechseln|Move here|Trasferisci qui"),
                                    ),
                                )
                                .clicked()
                        {
                            action = Some((src, i, None))
                        }
                    });
                if let Some(src) = target.1.filter(|v| v.0 != i) {
                    action = Some((*src, i, None))
                }
            }
        });
        if let Some((src, dst, j)) = action {
            transfer(&mut s, src, dst, j)?;
            p.set_json("squads.json", &s)?;
            self.selected = None;
        }
        Ok(())
    }
}
fn choose(ui: &mut Ui, c: &Value, id: &mut usize, salt: usize) {
    egui::ComboBox::from_id_salt(("team", salt))
        .selected_text(text(&c[*id]["name"]))
        .show_ui(ui, |ui| {
            for i in 0..64 {
                ui.selectable_value(id, i, text(&c[i]["name"]));
            }
        });
}

fn texture(ctx: &egui::Context, img: image::RgbaImage) -> egui::TextureHandle {
    ctx.load_texture(
        "workshop",
        egui::ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        ),
        egui::TextureOptions::NEAREST,
    )
}
fn shirt(ui: &mut Ui, k: &Value) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(65., 108.), egui::Sense::hover());
    let a = color(text(&k["shirt"]));
    let b = k["second"].as_str().map(color).unwrap_or(a);
    for (y, line) in [
        "    ###    ",
        "    ooo    ",
        "    ooo    ",
        "  aaaaaaa  ",
        " aaabaaaba ",
        " aaababaaa ",
        " ooababaoo ",
        " ooababaoo ",
        "   ababa   ",
        "   sssss   ",
        "   ss ss   ",
        "   ss ss   ",
        "   oo oo   ",
        "   aa aa   ",
        "   aa aa   ",
        "  ### ###  ",
    ]
    .iter()
    .enumerate()
    {
        for (x, c) in line.chars().enumerate() {
            let col = match c {
                'a' => a,
                'b' => b,
                's' => color(text(&k["shorts"])),
                '#' => Color32::from_gray(25),
                'o' => Color32::from_rgb(220, 162, 112),
                _ => continue,
            };
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    r.min + egui::vec2(x as f32 * 6., y as f32 * 6.),
                    egui::vec2(6., 6.),
                ),
                0.,
                col,
            );
        }
    }
}
impl Studio {
    fn profile(
        &mut self,
        ui: &mut Ui,
        p: &Package,
        l: Lang,
        c: &Value,
        club: &mut usize,
    ) -> Result<()> {
        ui.horizontal(|ui| {
            choose(ui, c, club, 2);
            ui.checkbox(&mut self.classic, "Classic");
            ui.checkbox(&mut self.night, l.t("Flutlicht|Floodlights|Riflettori"));
        });
        let i = *club;
        let k = p.json("kits.json")?;
        let s = p.json("squads.json")?;
        let key = format!(
            "club{i}{}{}-{}-{}",
            self.classic,
            self.night,
            stadium_data(p).map_or(0, crc32fast::hash),
            p.entries.get("kits.json").map_or(0, |v| crc32fast::hash(v))
        );
        if !self.cache.contains_key(&key) {
            if self.cache.len() > 12 {
                self.cache.clear()
            }
            let (name, raw) = read_package_crest(p, i)?;
            let image = if self.classic {
                render_crest_classic_like_game(&name, &raw)?
            } else {
                render_crest_like_game(&name, &raw, 224)?
            };
            self.cache.insert(key.clone(), texture(ui.ctx(), image));
            if let Some(a) = StadiumArchive::from_package(p)?
                && let Some(map) = a.info.clubs.iter().find(|r| r.club_id as usize == i)
            {
                use crate::hd::pixel2::{Competition, Venue};
                let mut v = Venue::from_match(map.reference_capacity, 5, Competition::Liga);
                v.club = Some(i as u8);
                v.lights = Some(self.night);
                v.fill = 85;
                self.cache.insert(
                    format!("v{key}"),
                    texture(ui.ctx(), render_stadium_preview(p, v)?),
                );
            }
        }
        ui.horizontal(|ui| {
            ui.image((self.cache[&key].id(), egui::vec2(112., 112.)));
            for side in ["home", "away"] {
                ui.vertical(|ui| {
                    shirt(ui, &k[i][side]);
                    ui.label(side);
                });
            }
            ui.vertical(|ui| {
                ui.heading(text(&c[i]["name"]));
                ui.label(stats(&s, i, p.start_year()));
                ui.label(format!(
                    "{} · {} · #{}",
                    text(&c[i]["stadium"]["name"]),
                    c[i]["stadium"]["capacity"],
                    c[i]["previousTable"]["rank"]
                        .as_u64()
                        .or(c[i]["previousRank"].as_u64())
                        .unwrap_or_default()
                ));
            });
        });
        if let Some(t) = self.cache.get(&format!("v{key}")) {
            show_panorama(ui, t);
        } else {
            ui.label(l.t("Standardstadion|Generic stadium|Stadio generico"));
        }
        for x in players(&s, i) {
            ui.monospace(format!(
                "{:4} {:26}  {}",
                text(&x["position"]),
                text(&x["name"]),
                x["market_value_eur"]
            ));
        }
        Ok(())
    }
    fn leagues(&mut self, ui: &mut Ui, p: &mut Package, c: &Value, l: Lang) -> Result<()> {
        let comp = p.json("competitions.json")?;
        ui.label(l.t("Vereine zum Tauschen ziehen · Grün Aufstieg · Gold Relegation · Rot Abstieg|Drag clubs to swap · Green up · Gold play-off · Red down|Trascina per scambiare · Verde promozione · Oro spareggio · Rosso retrocessione"));
        let mut start = 0;
        let mut move_pair = None;
        ui.columns(4, |cols| {
            for (i, col) in cols.iter_mut().enumerate() {
                let r = &comp["leagues"][i];
                let n = if i == 3 {
                    64usize.saturating_sub(start)
                } else {
                    r["teamCount"].as_u64().unwrap_or(0).min(20) as usize
                };
                col.strong(if i == 3 { "Pool" } else { text(&r["name"]) });
                let prev = &comp["leagues"][i.saturating_sub(1)];
                let up = if i == 0 {
                    0
                } else {
                    prev["directRelegation"].as_u64().unwrap_or(0) as usize
                };
                let down = r["directRelegation"].as_u64().unwrap_or(0) as usize;
                for j in 0..n {
                    let id = start + j;
                    let colr = if i == 3 {
                        Color32::LIGHT_GRAY
                    } else if j < up {
                        Color32::LIGHT_GREEN
                    } else if j + down >= n {
                        Color32::LIGHT_RED
                    } else if (i > 0 && j == up && prev["relegationPlayoff"] == true)
                        || (j + down + 1 == n && r["relegationPlayoff"] == true)
                    {
                        Color32::GOLD
                    } else {
                        Color32::WHITE
                    };
                    let resp = col.add_sized(
                        [col.available_width(), 24.],
                        egui::Button::new(
                            egui::RichText::new(format!("{:02} {}", j + 1, text(&c[id]["name"])))
                                .color(colr),
                        )
                        .truncate()
                        .sense(egui::Sense::drag()),
                    );
                    resp.dnd_set_drag_payload(id);
                    if let Some(a) = resp.dnd_release_payload::<usize>() {
                        move_pair = Some((*a, id))
                    }
                }
                start += n;
            }
        });
        if let Some((a, b)) = move_pair {
            swap(p, a, b)?;
            self.invalidate()
        }
        Ok(())
    }
    fn launch(&mut self, root: &Path, p: &Package, play: bool, card: Option<(u8, String, bool)>) {
        let q = p.clone();
        let dir = root.to_owned();
        self.report.clear();
        self.cache.remove("preview");
        self.job = Some(std::thread::spawn(move || sandbox(&dir, &q, play, card)));
    }
    fn presentation(
        &mut self,
        ui: &mut Ui,
        p: &mut Package,
        l: Lang,
        root: &Path,
        dialogs: &mut DialogManager,
    ) -> Result<()> {
        ui.horizontal_wrapped(|ui| {
            for (i, key) in [
                "Liga|League|Campionato",
                "Pokal|Cup|Coppa",
                "Champions League",
                "Conference League",
                "Europa League",
                "Relegation|Play-off|Spareggio",
                "Meister|Champion|Campione",
            ]
            .iter()
            .enumerate()
            {
                if ui.selectable_value(&mut self.mode, i, l.t(key)).changed() {
                    self.cache.remove("preview");
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.checkbox(&mut self.wide, "16:9").changed() {
                self.cache.remove("preview");
            }
            for (i, key) in ["DE", "EN", "IT"].iter().enumerate() {
                if ui.selectable_value(&mut self.language, i, *key).changed() {
                    self.cache.remove("preview");
                }
            }
            if ui.button("SVG · Flag").clicked() {
                dialogs.open_file("studio_flag", &["svg"], Some(root))
            }
            if let Some(key) = ["", "cup", "champions", "conference", "europa", "", "league"]
                [self.mode]
                .split_whitespace()
                .next()
                && ui.button("PNG / WebP · Trophy").clicked()
            {
                dialogs.open_file(format!("studio_trophy_{key}"), &["png", "webp"], Some(root))
            }
        });
        let key = "presentation/pre-match.json";
        let mut style = p.json(key)?;
        let mut offset = style["leagueTitleOffsetY"].as_i64().unwrap_or(0);
        if ui
            .add(egui::Slider::new(&mut offset, -100..=100).text("Y · Liga"))
            .changed()
        {
            style["leagueTitleOffsetY"] = json!(offset);
            p.set_json(key, &style)?
        }
        if ui
            .add_enabled(
                self.job.is_none(),
                egui::Button::new(l.t("Vorschau rendern|Render preview|Mostra anteprima")),
            )
            .clicked()
        {
            let comp = p.json("competitions.json")?;
            let title = [
                ["LIGASPIEL", "LEAGUE MATCH", "PARTITA DI CAMPIONATO"][self.language],
                text(&comp["nationalCup"]["name"]),
                "CHAMPIONS LEAGUE",
                "CONFERENCE LEAGUE",
                "EUROPA LEAGUE",
                ["RELEGATION", "PLAY-OFF", "SPAREGGIO"][self.language],
                text(&comp["leagues"][0]["name"]),
            ][self.mode];
            self.launch(
                root,
                p,
                false,
                Some(([0, 2, 4, 8, 16, 0, 1][self.mode], title.into(), self.wide)),
            );
        }
        if let Some(t) = self.cache.get("preview") {
            ui.add(egui::Image::new(t).max_width(ui.available_width().min(880.)));
        }
        Ok(())
    }
}

impl Studio {
    fn pending_ui(&mut self, ui: &mut Ui, l: Lang, p: &mut Package) -> bool {
        if let Some((_, s)) = &self.pending {
            ui.label(l.t("Vorschau · Noch nicht übernommen|Preview · No changes yet|Anteprima · Nessuna modifica applicata"));
            egui::ScrollArea::vertical()
                .id_salt("csv-review")
                .max_height((ui.available_height() - 84.).max(95.).min(420.))
                .show(ui, |ui| {
                    ui.monospace(s);
                });
            ui.horizontal(|ui| {
                if ui.button(l.t("Übernehmen|Apply|Applica")).clicked() {
                    self.pending.take().unwrap().0.apply(p);
                    self.invalidate();
                    self.report.clear();
                }
                if ui.button(l.t("Abbrechen|Cancel|Annulla")).clicked() {
                    self.pending = None
                }
            });
            return true;
        }
        false
    }
    fn csv_buttons(&mut self, ui: &mut Ui, l: Lang, d: &mut DialogManager, root: &Path) {
        ui.label(l.t("UTF-8 · Semikolon · Slot ab 0|UTF-8 · semicolon · slots start at 0|UTF-8 · punto e virgola · slot da 0"));
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(l.t("CSV-Vorlage speichern|Export CSV template|Esporta modello CSV"))
                .clicked()
            {
                d.save_file(
                    "studio_export",
                    format!("{}.csv", tables::FILES[self.csv_idx]),
                    Some(root),
                )
            }
            if ui
                .button(
                    l.t("Bestehende Zeilen ändern|Update existing rows|Aggiorna righe esistenti"),
                )
                .clicked()
            {
                d.open_file("studio_csv", &["csv"], Some(root))
            }
        });
        if self.csv_idx == 1 {
            ui.separator();
            ui.strong(
                l.t("Komplette Kader importieren|Import complete squads|Importa rose complete"),
            );
            ui.label(l.t("Jeder aufgeführte Verein erhält eine neue Spielerliste. Nicht aufgeführte Spieler dieser Vereine entfallen.|Each listed club gets a new squad. Its omitted players are removed.|Ogni club elencato riceve una nuova rosa. I giocatori omessi vengono rimossi."));
            ui.monospace("slot;index;name;position;market_value_eur;birth_date;age;foot");
            ui.horizontal_wrapped(|ui| {
                for (tag, key) in [
                    (
                        "studio_teams",
                        "Nur enthaltene Vereine|Listed clubs only|Solo club elencati",
                    ),
                    ("studio_all", "Alle 64 Vereine|All 64 clubs|Tutti i 64 club"),
                ] {
                    if ui.button(l.t(key)).clicked() {
                        d.open_file(tag, &["csv"], Some(root))
                    }
                }
            });
        }
    }
    fn poll(&mut self, ctx: &egui::Context) -> Result<()> {
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            let (s, img) = self
                .job
                .take()
                .unwrap()
                .join()
                .map_err(|_| anyhow::anyhow!("preview"))??;
            if let Some(img) = img {
                self.cache.insert("preview".into(), texture(ctx, img));
            } else {
                self.report = s
            }
        }
        Ok(())
    }
    fn receive(&mut self, p: &mut Package, r: DialogResult, l: Lang) -> Result<()> {
        match r.kind {
            DialogKind::SaveFile { tag } if tag == "studio_export" => {
                let bytes = tables::export(p, self.csv_idx)?;
                use std::io::Write;
                fs::File::create_new(&r.path)?.write_all(&bytes)?;
                self.report = r.path.display().to_string();
            }
            DialogKind::PickFile { tag, .. } => {
                if matches!(tag.as_str(), "studio_csv" | "studio_teams" | "studio_all") {
                    ensure!(fs::metadata(&r.path)?.len() <= 8_000_000, "CSV > 8 MB");
                }
                let bytes = fs::read(&r.path)?;
                if tag == "studio_teams" || tag == "studio_all" {
                    let (q, log) = tables::replace_squads(p, &bytes, tag == "studio_all", l)?;
                    self.pending = Some((Snapshot::from(&q), log));
                } else if tag == "studio_csv" {
                    let (q, log) = tables::import(p, self.csv_idx, &bytes)?;
                    self.pending = Some((Snapshot::from(&q), log));
                } else if tag == "studio_flag" {
                    ensure!(
                        bytes.len() <= 524288 && !bytes.starts_with(&[31, 139]),
                        "SVG 512 KiB"
                    );
                    decode_image("svg", &bytes)?;
                    let mut v = p.json("presentation/pre-match.json")?;
                    v["flagSvg"] = json!("presentation/flag.svg");
                    p.set_json("presentation/pre-match.json", &v)?;
                    p.entries.insert("presentation/flag.svg".into(), bytes);
                } else if let Some(key) = tag.strip_prefix("studio_trophy_") {
                    let img = image::load_from_memory(&bytes)?.into_rgba8();
                    ensure!(
                        img.width() <= img.height()
                            && img.height() <= 2048
                            && img.pixels().any(|a| a[3] > 0),
                        "WebP/PNG · W ≤ H ≤ 2048"
                    );
                    ensure!(
                        p.json("presentation/pre-match.json")?["version"] == 2,
                        "presentation v2"
                    );
                    p.entries.insert(
                        format!("presentation/trophies/{key}.webp"),
                        encode_webp(&img)?,
                    );
                    p.dirty = true;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        root: &Path,
        p: &mut Package,
        club: &mut usize,
        d: &mut DialogManager,
        done: &mut Option<DialogResult>,
    ) -> Result<()> {
        if done.as_ref().is_some_and(|r|matches!(&r.kind,DialogKind::SaveFile{tag}|DialogKind::PickFile{tag,..} if tag.starts_with("studio_"))){self.receive(p,done.take().unwrap(),l)?;}
        self.poll(ui.ctx())?;
        ui.horizontal_wrapped(|ui| {
            for (i, key) in [
                "Vereinsprofil|Club profile|Profilo",
                "Transfers|Transfers|Trasferimenti",
                "Ligaplan|League grid|Campionati",
                "Präsentation|Presentation|Presentazione",
                "Prüfen|Check|Verifica",
                "CSV",
                "Sicherungen|Backups|Backup",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.page, i, l.t(key));
            }
        });
        ui.separator();
        if self.job.is_some() {
            ui.spinner();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
        egui::ScrollArea::vertical().id_salt(("studio",self.page)).show(ui,|ui|->Result<()>{
 let c=p.json("clubs.json")?;
 if self.pending_ui(ui,l,p){return Ok(())}
 match self.page{
 0=>self.profile(ui,p,l,&c,club)?,
 1=>self.teams(ui,l,p,&c,club)?,
 2=>self.leagues(ui,p,&c,l)?,
 3=>{ui.add_enabled_ui(self.job.is_none(),|ui|self.presentation(ui,p,l,root,d)).inner?;},
 4=>{
 ui.horizontal_wrapped(|ui|->Result<()>{
 if ui.button(l.t("Hinweise suchen|Find issues|Cerca problemi")).clicked(){self.notes=audit(p,l)?;self.report=format!("{} · {}",l.t("Hinweise|Issues|Avvisi"),self.notes.len());}
 for (play,key) in [(false,"Paketlader prüfen|Check with game|Verifica nel gioco"),(true,"Testspiel (temporär)|Test game (temporary)|Test temporaneo")]{
 if ui.add_enabled(self.job.is_none(),egui::Button::new(l.t(key))).clicked(){self.launch(root,p,play,None)}
 }
 Ok(())}).inner?;
 ui.label(&self.report);
 for (i,s) in &self.notes{if *i<64{if ui.link(s).clicked(){*club=*i;self.page=0;}}else{ui.label(s);}}
 }
 5=>{
 ui.horizontal_wrapped(|ui|{for (i,name) in tables::FILES.iter().enumerate(){ui.selectable_value(&mut self.csv_idx,i,*name);}});
 self.csv_buttons(ui,l,d,root);
 ui.label(&self.report);
 }
 _=>{
 ui.label(l.t("Sicherung zuerst als Entwurf laden. Erst Speichern ersetzt das Paket.|Restore as draft, then save to replace.|Ripristina come bozza, poi salva."));
 let mut backups=vec![];
 for item in fs::read_dir(p.path.parent().context("path")?)?{
 let entry=item?;let n=entry.file_name().to_string_lossy().to_string();
 if n.starts_with(&format!("{}.",p.id()))&&n.ends_with(".bmpdata.bak"){backups.push((entry.metadata()?.modified()?,entry.path()));}
 }
 backups.sort_by(|a,b|b.cmp(a));
 for (idx,(_,path)) in backups.iter().enumerate(){
 if ui.button(format!("#{}  {}",idx+1,path.file_name().unwrap().to_string_lossy())).clicked(){
 let mut q=Package::read_as(path,&p.path)?;q.validate()?;q.structural_change=true;
 self.pending=Some((Snapshot::from(&q),path.display().to_string()));
 }
 }
 }
 }
 Ok(())
 }).inner
    }
}
