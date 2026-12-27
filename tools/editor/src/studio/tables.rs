use super::*;
pub const FILES: [&str; 6] = [
    "clubs",
    "squads",
    "kits",
    "foreign",
    "coefficients",
    "previousTable",
];
const HEAD: [&str; 6] = [
    "slot;name;stadium.name;stadium.capacity",
    "slot;index;name;position;market_value_eur;birth_date;age;foot",
    "slot;home.shirt;home.shorts;home.second;away.shirt;away.shorts;away.second",
    "slot;name;country;strength",
    "index;code;name;seasons.0;seasons.1;seasons.2;seasons.3;seasons.4",
    "slot;previousTable.wins;previousTable.draws;previousTable.losses;previousTable.goals_for;previousTable.goals_against;previousTable.rank;previousPoints.0;previousPoints.1;previousGoals.0;previousGoals.1;previousRank",
];
fn name(i: usize) -> String {
    format!("{}.json", FILES[if i == 5 { 0 } else { i }])
}
fn cell(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        _ => v.to_string(),
    }
}
fn path(k: &str) -> String {
    format!("/{}", k.replace('.', "/"))
}
pub fn export(p: &Package, i: usize) -> Result<Vec<u8>> {
    let mut w = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(vec![239, 187, 191]);
    let cols: Vec<_> = HEAD[i].split(';').collect();
    w.write_record(&cols)?;
    let data = p.json(&name(i))?;
    for (slot, row) in data.as_array().context("rows")?.iter().enumerate() {
        let players = i == 1;
        let rows = if players {
            row["players"].as_array().context("players")?.as_slice()
        } else {
            std::slice::from_ref(row)
        };
        for (idx, r) in rows.iter().enumerate() {
            w.write_record(cols.iter().map(|k| match *k {
                "slot" => cell(&row["slot"]),
                "index" => if players { idx } else { slot }.to_string(),
                _ => cell(r.pointer(&path(k)).unwrap_or(&Value::Null)),
            }))?;
        }
    }
    Ok(w.into_inner()?)
}
pub fn import(p: &Package, i: usize, bytes: &[u8]) -> Result<(Package, String)> {
    ensure!(bytes.len() <= 8_000_000, "CSV > 8 MB");
    let mut reader = csv::ReaderBuilder::new().delimiter(b';').from_reader(bytes);
    ensure!(
        reader.headers()?.iter().eq(HEAD[i].split(';')),
        "CSV: {}",
        HEAD[i]
    );
    let mut q = p.clone();
    let mut data = q.json(&name(i))?;
    let mut seen = std::collections::HashSet::new();
    let mut log = String::new();
    let mut count = 0;
    for (line, row) in reader.records().enumerate() {
        let r = row?;
        let n = line + 2;
        let id = r[0].parse::<usize>()?;
        let idx = if i == 1 { r[1].parse::<usize>()? } else { 0 };
        ensure!(seen.insert((id, idx)), "CSV {n}: duplicate");
        let slot = id
            .checked_sub(if i == 3 { 64 } else { 0 })
            .context("slot")?;
        let mut obj = data.get_mut(slot).context("slot")?;
        if i == 1 {
            obj = obj["players"].get_mut(idx).context("index")?
        }
        let at_start = count;
        for (key, s) in HEAD[i].split(';').zip(&r) {
            if matches!(key, "slot" | "index") {
                continue;
            }
            let ptr = path(key);
            let old = obj.pointer(&ptr).unwrap_or(&Value::Null);
            if cell(old) == s {
                continue;
            }
            let text = match key {
                "name" => {
                    ensure!(
                        valid_bmp_text(s, [22, 25, 0, 19, 20, 0][i]) && !s.trim().is_empty(),
                        "CSV {n}: name"
                    );
                    true
                }
                "position" => {
                    ensure!(matches!(s, "TW" | "AB" | "MF" | "ST"), "CSV {n}: position");
                    true
                }
                "country" | "code" => {
                    ensure!(
                        s.len() == 3 && s.bytes().all(|c| c.is_ascii_uppercase()),
                        "CSV {n}: code"
                    );
                    true
                }
                "birth_date" | "foot" | "stadium.name" => true,
                _ if i == 2 => {
                    ensure!(
                        valid_hex_rgb(s) || (key.ends_with(".second") && s.is_empty()),
                        "CSV {n}: RGB"
                    );
                    true
                }
                _ => false,
            };
            let v = if s.is_empty()
                && (matches!(key, "age" | "foot" | "birth_date") || key.ends_with(".second"))
            {
                Value::Null
            } else if text {
                json!(s)
            } else if key.starts_with("seasons.") {
                let x = s.replace(',', ".").parse::<f64>()?;
                ensure!((0.0..=31.875).contains(&x), "CSV {n}: seasons");
                json!(x)
            } else {
                let x = s
                    .parse::<u32>()
                    .with_context(|| format!("CSV {n}: {key}"))?;
                ensure!(
                    match key {
                        "age" => (15..=55).contains(&x),
                        "strength" => x <= 99,
                        "stadium.capacity" => x > 0,
                        _ if i == 5 => x <= 255,
                        _ => true,
                    },
                    "CSV {n}: {key}"
                );
                json!(x)
            };
            count += 1;
            if count <= 40 {
                log.push_str(&format!("#{id}/{idx} {key}   {} → {s}\n", cell(old)))
            }
            if let Some(t) = obj.pointer_mut(&ptr) {
                *t = v
            } else if let Some((parent, child)) = key.split_once('.') {
                ensure!(
                    !child.starts_with(|c: char| c.is_ascii_digit())
                        && (obj[parent].is_null() || obj[parent].is_object()),
                    "CSV {n}: {key}"
                );
                obj[parent][child] = v
            } else {
                obj[key] = v
            }
        }
        if i == 4 && count > at_start {
            obj["total"] = json!(
                obj["seasons"]
                    .as_array()
                    .context("seasons")?
                    .iter()
                    .filter_map(Value::as_f64)
                    .sum::<f64>()
            )
        }
    }
    if count == 0 {
        return Ok((q, "Δ 0".into()));
    }
    if i == 0 {
        for file in ["squads.json", "kits.json"] {
            let mut rows = q.json(file)?;
            for (slot, r) in array(&mut rows)?.iter_mut().take(64).enumerate() {
                r[if file == "kits.json" { "name" } else { "club" }] = data[slot]["name"].clone()
            }
            q.set_json(file, &rows)?;
        }
    }
    q.set_json(&name(i), &data)?;
    q.validate()?;
    Ok((q, format!("Δ {count} · max. 40\n{log}")))
}

/// Replace the complete player lists of the clubs represented in this file.
/// Keep the old edit-by-index importer separate, so sparse edits remain safe.
pub fn replace_squads(p: &Package, bytes: &[u8], all: bool, l: Lang) -> Result<(Package, String)> {
    ensure!(bytes.len() <= 8_000_000, "CSV > 8 MB");
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .trim(csv::Trim::All)
        .from_reader(bytes);
    let h = reader.headers()?.clone();
    for (pos, k) in h.iter().enumerate() {
        ensure!(
            HEAD[1].split(';').any(|v| v == k) && !h.iter().take(pos).any(|v| v == k),
            "CSV: {k} · {}",
            HEAD[1]
        );
    }
    for key in ["slot", "name"] {
        ensure!(h.iter().any(|k| k == key), "CSV: {key} required")
    }
    let mut groups: BTreeMap<usize, BTreeMap<usize, Value>> = BTreeMap::new();
    for row in reader.records() {
        let r = row?;
        let n = r.position().map_or(0, |p| p.line());
        let cell = |key: &str| {
            h.iter()
                .position(|k| k == key)
                .and_then(|i| r.get(i))
                .unwrap_or("")
        };
        let slot = cell("slot")
            .parse::<usize>()
            .with_context(|| format!("CSV {n}: slot"))?;
        ensure!(slot < 64, "CSV {n}: slot {slot} (0–63)");
        let team = groups.entry(slot).or_default();
        let idx = if h.iter().any(|k| k == "index") {
            cell("index")
                .parse::<usize>()
                .with_context(|| format!("CSV {n}: index"))?
        } else {
            team.len()
        };
        ensure!(
            idx < 20 && !team.contains_key(&idx),
            "CSV {n}: #{slot} · index {idx} (0–19, unique)"
        );
        let name = cell("name");
        ensure!(
            !name.is_empty()
                && !name.chars().any(char::is_control)
                && bmp_formats::font::encode_cp437(name).len() < bmp_formats::mana::PLAYER_NAME_LEN,
            "CSV {n}: name {name} (CP437, 1–25)"
        );
        let mut player = json!({"name":name});
        for key in ["position", "foot", "birth_date", "market_value_eur", "age"] {
            let s = cell(key);
            if s.is_empty() {
                continue;
            }
            player[key] = match key {
                "position" => {
                    ensure!(
                        matches!(s, "TW" | "AB" | "MF" | "ST"),
                        "CSV {n}: position {s} (TW/AB/MF/ST)"
                    );
                    json!(s)
                }
                "foot" => {
                    ensure!(
                        matches!(s, "L" | "R" | "L+R"),
                        "CSV {n}: foot {s} (L/R/L+R)"
                    );
                    json!(s)
                }
                "birth_date" => {
                    ensure!(
                        s.as_bytes().get(4) == Some(&b'-')
                            && s.as_bytes().get(7) == Some(&b'-')
                            && valid_iso_date(s),
                        "CSV {n}: birth_date {s} (YYYY-MM-DD)"
                    );
                    json!(s)
                }
                _ => {
                    let v = s
                        .parse::<u32>()
                        .with_context(|| format!("CSV {n}: {key} {s}"))?;
                    ensure!(
                        key != "age" || (15..=55).contains(&v),
                        "CSV {n}: age {s} (15–55)"
                    );
                    json!(v)
                }
            };
        }
        team.insert(idx, player);
    }
    ensure!(!groups.is_empty(), "CSV: 0");
    ensure!(
        !all || groups.len() == 64,
        "CSV: {}/64 · slot {:?}",
        groups.len(),
        (0..64)
            .filter(|i| !groups.contains_key(i))
            .collect::<Vec<_>>()
    );
    let mut squads = p.json("squads.json")?;
    let clubs = p.json("clubs.json")?;
    let mut log = format!(
        "{} · {}/64\n",
        l.t("Kompletter Kaderersatz|Full squad replacement|Sostituzione rose"),
        groups.len()
    );
    let mut total = (0, 0);
    for (slot, team) in groups {
        ensure!(
            team.keys().copied().eq(0..team.len()),
            "CSV #{slot}: index 0…{}",
            &team.len() - 1
        );
        let row = squads.get_mut(slot).context("squads.json: slot")?;
        ensure!(row["slot"] == slot, "squads.json #{slot}");
        let old = row["players"].as_array().context("players")?.len();
        let new: Vec<_> = team.into_values().collect();
        total.0 += old;
        total.1 += new.len();
        let warning = if new.iter().any(|v| v["position"] == "TW") {
            ""
        } else {
            l.t(" · kein TW angegeben| · no GK listed| · portiere assente")
        };
        log.push_str(&format!(
            "#{slot:02}  {}    {old} → {}{warning}\n    {}\n",
            text(&clubs[slot]["name"]),
            new.len(),
            new.iter()
                .map(|x| text(&x["name"]))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        for x in &new {
            let name = text(&x["name"]);
            if !valid_bmp_text(name, 25) {
                log.push_str(&format!("    ! {} · {name}\n",l.t("Spiel kann Sonderzeichen ersetzen|Game may substitute characters|Il gioco può sostituire i caratteri")));
            }
        }
        if row["players"].as_array() != Some(&new) {
            row["players"] = Value::Array(new);
            if let Some(obj) = row.as_object_mut() {
                obj.remove("source");
                obj.remove("fetched");
            }
        }
    }
    let mut q = p.clone();
    q.set_json("squads.json", &squads)?;
    Ok((
        q,
        format!(
            "{}  {} → {}\n{log}",
            l.t("Spieler|Players|Giocatori"),
            total.0,
            total.1
        ),
    ))
}
