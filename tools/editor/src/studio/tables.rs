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
