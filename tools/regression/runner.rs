use serde_json::{Value as V, json};
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
type R<T> = Result<T, Box<dyn std::error::Error>>;
const YEARS: usize = 5;

fn copy_dir(src: &Path, dst: &Path) -> R<()> {
    fs::create_dir_all(dst)?;
    for item in fs::read_dir(src)? {
        let item = item?;
        let path = item.path();
        let to = dst.join(item.file_name());
        if item.file_type()?.is_dir() {
            copy_dir(&path, &to)?;
        } else if item.file_type()?.is_file() {
            fs::copy(path, to)?;
        }
    }
    Ok(())
}
fn worker(dir: &Path, args: &[&str], vars: &[(&str, &str)], log: &Path) -> R<()> {
    let out = File::create(log)?;
    let mut child = Command::new(dir.join("worker.exe"))
        .current_dir(dir)
        .args(args)
        .env_remove("BMP_DATA")
        .env_remove("BMP_LANG")
        .env_remove("QA_LOAD")
        .envs(vars.iter().copied())
        .stdout(out.try_clone()?)
        .stderr(Stdio::from(out))
        .spawn()?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(());
            }
            return Err(format!(
                "{status} · {} · {}",
                log.display(),
                String::from_utf8_lossy(&fs::read(log)?)
                    .chars()
                    .take(500)
                    .collect::<String>()
            )
            .into());
        }
        if start.elapsed() > Duration::from_secs(240) {
            child.kill()?;
            child.wait()?;
            return Err("Zeitlimit 240 s".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}
fn probe(
    root: &Path,
    side: &str,
    label: &str,
    seed: usize,
    human: usize,
    n: usize,
    id: &str,
    load: Option<&Path>,
) -> R<PathBuf> {
    let dest = root.join(label);
    fs::create_dir(&dest)?;
    let file = |s: &str| dest.join(s).to_string_lossy().to_string();
    let (a, b, c, trace, raw, save) = (
        seed.to_string(),
        human.to_string(),
        n.to_string(),
        file("trace.jsonl"),
        file("states.bin"),
        file("mid.MAN"),
    );
    let mut vars = vec![
        ("QA_SEED", a.as_str()),
        ("QA_MANAGERS", &b),
        ("QA_YEARS", &c),
        ("QA_TRACE", &trace),
        ("QA_RAW", &raw),
        ("QA_SAVE", &save),
        ("QA_ID", id),
    ];
    if let Some(p) = load {
        vars.push(("QA_LOAD", p.to_str().ok_or("Pfad")?))
    }
    worker(
        &root.join(side),
        &["qa-probe"],
        &vars,
        &dest.join("log.txt"),
    )?;
    Ok(dest)
}

fn delta(a: &V, b: &V, path: String) -> V {
    match (a, b) {
        (V::Array(x), V::Array(y)) if x.len() == y.len() => {
            for (i, (l, r)) in x.iter().zip(y).enumerate() {
                if l != r {
                    return delta(l, r, format!("{path}[{i}]"));
                }
            }
        }
        (V::Object(x), V::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                if x.get(k) != y.get(k) {
                    return delta(&a[k], &b[k], format!("{path}.{k}"));
                }
            }
        }
        _ => (),
    }
    json!({"field":path,"expected":a,"actual":b})
}
fn affected_club(state: &V, names: &V, field: &str) -> V {
    let parts: Vec<_> = field
        .split(['[', ']', '.'])
        .filter(|s| !s.is_empty())
        .collect();
    let index = |i: usize| {
        parts
            .get(i)
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(usize::MAX)
    };
    let i = index(1);
    let identity = match parts.first().copied() {
        Some("tables") if state["event"] == "archive" => &state["tables"][i][index(2)][0],
        Some("tables") => &state["tables"][i][0],
        Some("leagues") => &state["leagues"][i][index(2)],
        Some("clubs" | "squads" | "strength") if state["event"] == "data" => {
            return state["clubs"][i].clone();
        }
        Some("managers" | "squads" | "contracts") => {
            let Some(team) = state["managers"][i]["team"].as_u64() else {
                return V::Null;
            };
            &state["tables"][team as usize][0]
        }
        _ => return V::Null,
    };
    identity
        .as_u64()
        .map(|n| names[n as usize].clone())
        .unwrap_or(V::Null)
}
fn read_state(r: &mut impl Read) -> R<Vec<u8>> {
    let mut size = [0; 4];
    r.read_exact(&mut size)?;
    let n = u32::from_le_bytes(size);
    if n == 0 || n > 16_000_000 {
        return Err("Ungültige Spielstandlänge".into());
    }
    let mut v = vec![0; n as usize];
    r.read_exact(&mut v)?;
    Ok(v)
}
fn compare(left: &Path, right: &Path, n: usize) -> R<V> {
    let stream = |p: &Path| File::open(p.join("trace.jsonl")).map(|f| BufReader::new(f).lines());
    let raw = |p: &Path| File::open(p.join("states.bin")).map(BufReader::new);
    let (mut l, mut r, mut x, mut y) = (stream(left)?, stream(right)?, raw(left)?, raw(right)?);
    let (mut first, mut binary, mut count, mut checks, mut lines) = (V::Null, V::Null, 0, 0, 0);
    let mut seasons = vec![];
    let mut names = V::Null;
    let mut summary = V::Null;
    let mut matchdays = 0;
    let mut finals = 0;
    loop {
        let (a, b) = (l.next().transpose()?, r.next().transpose()?);
        if a.is_none() && b.is_none() {
            break;
        }
        lines += 1;
        let v: V = serde_json::from_str(a.as_deref().unwrap_or("null"))?;
        let kind = v["event"].as_str().unwrap_or("");
        if a != b {
            let w: V = serde_json::from_str(b.as_deref().unwrap_or("null"))?;
            if v != w {
                count += 1;
                if first.is_null() {
                    let change = delta(&v, &w, String::new());
                    let club = affected_club(&v, &names, change["field"].as_str().unwrap_or(""));
                    first = json!({"line":lines,"event":kind,"year":v["year"],"day":v["day"],"round":v["round"],"club":club,"change":change})
                }
                if v["event"] != w["event"] {
                    break;
                }
            }
        }
        match kind {
            "data" => names = v["clubs"].clone(),
            "archive_names" => names = v["clubs"].clone(),
            "summary" => summary = v,
            "archive" => {
                let name = |i: &V| {
                    i.as_u64()
                        .map(|j| names[j as usize].clone())
                        .unwrap_or(V::Null)
                };
                let winners: Vec<_> = v["winners"]
                    .as_array()
                    .ok_or("Pokalsieger")?
                    .iter()
                    .map(name)
                    .collect();
                if !name(&v["champion"]).as_str().is_some_and(|s| !s.is_empty())
                    || winners.len() != 4
                    || winners
                        .iter()
                        .any(|w| !w.as_str().is_some_and(|s| !s.is_empty()))
                {
                    return Err("Titelträger im Archiv unvollständig".into());
                }
                for (tier, (clubs, rounds)) in
                    [(18, 34), (18, 34), (20, 38)].into_iter().enumerate()
                {
                    let table = v["tables"][tier].as_array().ok_or("Tabelle fehlt")?;
                    if table.len() != clubs || table.iter().any(|t| t[1] != rounds) {
                        return Err(format!(
                            "Unvollständige Abschlusstabelle {} Liga {}",
                            v["year"],
                            tier + 1
                        )
                        .into());
                    }
                }
                seasons.push(json!({"year":v["year"],"champion":name(&v["champion"]),"winners":winners,"transfers":v["transfers"].as_array().unwrap().len(),"tables":v["tables"]}));
            }
            "start" | "match" | "office" | "final" | "end" => {
                checks += 1;
                if kind == "match" {
                    matchdays += 1
                }
                if kind == "final" {
                    finals += 1
                }
                let (p, q) = (read_state(&mut x)?, read_state(&mut y)?);
                if binary.is_null() && p != q {
                    let i = p
                        .iter()
                        .zip(&q)
                        .position(|(a, b)| a != b)
                        .unwrap_or(p.len().min(q.len()));
                    binary = json!({"line":lines,"offset":i,"expected":p.get(i),"actual":q.get(i)});
                }
            }
            _ => return Err("Unbekanntes Ereignis".into()),
        }
    }
    let complete = matchdays > 0
        && summary["seasons"] == n
        && finals == n
        && seasons.len() == n
        && summary["game_over"] == false
        && checks > n
        && x.fill_buf()?.is_empty()
        && y.fill_buf()?.is_empty();
    let status = if count > 0 {
        "diff"
    } else if !complete {
        "blocked"
    } else if !binary.is_null() {
        "review"
    } else {
        "pass"
    };
    Ok(
        json!({"status":status,"checks":checks,"matches":matchdays,"first":first,"raw":binary,"different":count,"completed":finals,"seasons":seasons,"end":summary["end"]}),
    )
}

fn pack(path: &Path) -> R<()> {
    let mut z = zip::ZipWriter::new(File::create(path.join("details.zip"))?);
    let files = ["trace.jsonl", "states.bin"];
    let opt = zip::write::FileOptions::default().compression_level(Some(2));
    z.start_file(files[0], opt)?;
    io::copy(&mut File::open(path.join(files[0]))?, &mut z)?;
    // XOR with the preceding save before compression. Save blocks exceed DEFLATE's window.
    z.start_file("states.xor", opt)?;
    let mut previous = Vec::new();
    let mut raw = BufReader::new(File::open(path.join(files[1]))?);
    while !raw.fill_buf()?.is_empty() {
        let state = read_state(&mut raw)?;
        let diff: Vec<u8> = state
            .iter()
            .enumerate()
            .map(|(i, b)| *b ^ previous.get(i).copied().unwrap_or(0))
            .collect();
        z.write_all(&(state.len() as u32).to_le_bytes())?;
        z.write_all(&diff)?;
        previous = state;
    }
    z.finish()?.sync_all()?;
    for name in files {
        fs::remove_file(path.join(name))?;
    }
    Ok(())
}
fn check(rows: &mut Vec<V>, label: &str, test: impl FnOnce() -> R<V>) {
    println!("  {label}");
    let mut v = test().unwrap_or_else(|e| json!({"status":"blocked","error":e.to_string()}));
    v["label"] = json!(label);
    println!("  → {}  {}", v["status"], v["error"].as_str().unwrap_or(""));
    rows.push(v);
}
fn ok(text: &str) -> V {
    json!({"status":"pass","note":text})
}
fn save_year(path: &Path) -> R<u16> {
    let save = bmp_formats::savegame::SaveGame::parse(&fs::read(path)?)?;
    Ok(bmp_game::state::GameState::from_savegame(&save)
        .map_err(|e| format!("{e:?}"))?
        .start_year)
}
fn run_ui(root: &Path, side: &str, lang: &str, script: &Path, id: &str) -> R<PathBuf> {
    let dir = root.join(side);
    let shots = root.join(format!(
        "{side}-{lang}-{id}-{}",
        script.file_stem().unwrap().to_string_lossy()
    ));
    let mut cmd = vec!["--lang", lang];
    if side == "ref" {
        cmd.extend(["--data", ".", "run"])
    } else {
        cmd.extend(["poc-run", id])
    }
    cmd.extend([
        "--script",
        script.to_str().unwrap(),
        "--shots",
        shots.to_str().unwrap(),
        "--time",
        "45817",
        "--time2",
        "45841",
    ]);
    worker(&dir, &cmd, &[], &shots.with_extension("log"))?;
    Ok(shots)
}
fn html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn report(root: &Path, build: &str, rows: &[V]) -> R<bool> {
    let passed = rows.iter().filter(|v| v["status"] == "pass").count();
    let mut h = String::from(
        r#"<!doctype html><html lang="de"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>BMP · Regression</title><style>
    body{background:#0d1929;color:#edf2fc;font:16px/1.5 system-ui;margin:5% auto;padding:0 4%;max-width:1080px}
    h1{font-size:clamp(24px,4vw,46px);margin:8px 0} header{border-top:5px solid #ecbd67;padding:22px 0}
    p,small{color:#b4c7df;overflow-wrap:anywhere} b,a{color:#ecbd67}article{padding:16px 21px;margin:9px 0;background:#172b44;border-radius:9px}
    strong{float:right;color:#7ce6bc}.diff{color:#ff918b}.blocked{color:#d2d7de}.review{color:#ffc864}
    table{width:100%;border-collapse:collapse;font-size:14px}td,th{text-align:left;padding:8px;border-bottom:1px solid #304661}
    details{margin-top:10px;overflow:auto}summary{cursor:pointer;color:#aecaf7}pre{white-space:pre-wrap;overflow-wrap:anywhere} </style>
    <header><b>BUNDESLIGA MANAGER PROFESSIONAL &nbsp; / &nbsp; MOD 2026</b><h1>1.4.0 &nbsp;↔&nbsp; 2.0 POC</h1>"#,
    );
    let main = &rows[..rows.len().min(6)];
    let seasons: usize = main
        .iter()
        .filter(|v| v["status"] == "pass")
        .map(|v| v["completed"].as_u64().unwrap_or(0) as usize)
        .sum();
    let checks: u64 = main.iter().filter_map(|v| v["checks"].as_u64()).sum();
    h += &format!(
        "<h2>{passed} von {} Prüfungen bestanden</h2><p>{seasons} von 30 Saisonpaaren vollständig identisch · {checks} verglichene Zustände im Hauptlauf</p><small>{}</small></header>",
        rows.len(),
        html(build)
    );
    for v in rows {
        let status = v["status"].as_str().unwrap();
        let badge = match status {
            "pass" => "✓ Bestanden",
            "diff" => "Abweichung",
            "review" => "Binärdaten prüfen",
            _ => "Nicht abgeschlossen",
        };
        h += &format!(
            "<article><strong class='{status}'>{badge}</strong>{}",
            html(v["label"].as_str().unwrap())
        );
        for k in ["error", "note", "first", "raw"] {
            if !v[k].is_null() {
                h += &format!(
                    "<pre>{}</pre>",
                    html(
                        &v[k]
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| v[k].to_string())
                    )
                )
            }
        }
        if let Some(list) = v["seasons"].as_array() {
            h += &format!(
                "<br><small>{} Prüfpunkte · {} abweichende Einträge</small><details><summary>Saisonergebnisse der Referenz</summary><table><tr><th>Jahr<th>Meister<th>DFB<th>Champions<th>Conference<th>Europa<th>Transfers",
                v["checks"], v["different"]
            );
            for s in list {
                h += "<tr>";
                for cell in [
                    &s["year"],
                    &s["champion"],
                    &s["winners"][0],
                    &s["winners"][1],
                    &s["winners"][2],
                    &s["winners"][3],
                    &s["transfers"],
                ] {
                    h += &format!(
                        "<td>{}",
                        html(
                            &cell
                                .as_str()
                                .map(str::to_owned)
                                .unwrap_or_else(|| cell.to_string())
                        )
                    )
                }
            }
            h += "</table></details>"
        }
        h += "</article>";
    }
    if root.join("generic.png").exists() {
        h += "<details><summary>Generisches Stadion beim importierten Verein</summary><img style='width:100%' src='generic.png' alt='Ersatzstadion'></details>"
    }
    h += "<p>Feste Startzeiten 45817 / 45841 plus Laufindex 0–2. Vereinsauswahl 2 bzw. 2 und 20. Spielstufe 2, Endlosspiel. Das Saisonprogramm beantwortet Dialoge automatisch. UI-Stichproben prüfen den Ablauf, keine visuelle Gleichheit oder Übersetzungsqualität.</p><a href='report.json'>JSON-Protokoll</a></html>";
    fs::write(
        root.join("report.json"),
        serde_json::to_vec_pretty(&json!({"build":build,"checks":rows}))?,
    )?;
    fs::write(root.join("index.html"), h)?;
    Ok(passed == rows.len())
}

fn suite() -> R<bool> {
    let here = env::current_exe()?.parent().unwrap().to_owned();
    let base = here.parent().unwrap();
    let bin = here.join("bin");
    let build = fs::read_to_string(bin.join("build.txt"))?;
    let root = here.join(format!(
        "QA-{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs()
    ));
    fs::create_dir(&root)?;
    let source = |key: &str, path: &str| {
        env::var_os(key)
            .map(PathBuf::from)
            .unwrap_or_else(|| base.join(path))
    };
    let poc = source("BMP_QA_POC", "BMP 2.0 POC");
    let old = source("BMP_QA_REF", "BMP Mod 2026 Windows 1.4.0 HD/data");
    let dos = source("BMP_QA_DOS", "Versionen/Bundesliga_Manager_Professional");
    let p = root.join("poc");
    let f = root.join("ref");
    let mut rows = vec![];
    for (name, d) in [("ref", &f), ("poc", &p)] {
        fs::create_dir(d)?;
        fs::copy(bin.join(format!("{name}.exe")), d.join("worker.exe"))?;
        fs::copy(poc.join("SDL2.dll"), d.join("SDL2.dll"))?;
    }
    for k in ["data", "assets/General", "assets/HD"] {
        copy_dir(&poc.join(k), &p.join(k))?
    }
    for k in ["MANA.DAT", "MOD2026.DAT"] {
        fs::copy(old.join(k), f.join(k))?;
    }
    println!("BMP-QA · {}", root.display());
    for humans in 1..=2 {
        for seed in 0..3 {
            let tag = format!("M{humans}-S{seed}");
            check(
                &mut rows,
                &format!("{tag} · {humans} Manager · 2026/27 bis 2030/31"),
                || {
                    let a = probe(
                        &root,
                        "ref",
                        &format!("{tag}-ref"),
                        seed,
                        humans,
                        YEARS,
                        "mod2026",
                        None,
                    )?;
                    let b = probe(
                        &root,
                        "poc",
                        &format!("{tag}-poc"),
                        seed,
                        humans,
                        YEARS,
                        "mod2026",
                        None,
                    )?;
                    let mut v = compare(&a, &b, YEARS)?;
                    v["seed"] = json!([45817 + seed, 45841 + seed]);
                    v["managers"] = json!(humans);
                    if v["status"] == "pass"
                        && (!a.join("mid.MAN").is_file() || !b.join("mid.MAN").is_file())
                    {
                        return Err("Kein Zwischenstand".into());
                    }
                    if seed == 0 && humans == 1 {
                        let c =
                            probe(&root, "poc", "repeat", seed, humans, YEARS, "mod2026", None)?;
                        v["repeat"] = compare(&b, &c, YEARS)?;
                        pack(&c)?;
                    }
                    pack(&a)?;
                    pack(&b)?;
                    Ok(v)
                },
            );
        }
    }
    let repeat = rows[0]
        .as_object_mut()
        .unwrap()
        .remove("repeat")
        .unwrap_or(json!({"status":"blocked"}));
    check(&mut rows, "Wiederholbarkeit · POC · M1-S0", || Ok(repeat));
    for h in 1..=2 {
        check(
            &mut rows,
            &format!("Speichern und Fortsetzen · {h} Manager · 1.4.0 → POC"),
            || {
                let old = root.join(format!("M{h}-S0-ref/mid.MAN"));
                let new = root.join(format!("M{h}-S0-poc/mid.MAN"));
                if fs::read(&old)? != fs::read(&new)? {
                    return Err("Zwischenstände abweichend".into());
                }
                let a = probe(
                    &root,
                    "ref",
                    &format!("load{h}-ref"),
                    0,
                    h,
                    1,
                    "mod2026",
                    Some(&old),
                )?;
                let b = probe(
                    &root,
                    "poc",
                    &format!("load{h}-poc"),
                    0,
                    h,
                    1,
                    "mod2026",
                    Some(&old),
                )?;
                let v = compare(&a, &b, 1)?;
                pack(&a)?;
                pack(&b)?;
                Ok(v)
            },
        );
    }
    let script = fs::read_to_string(bin.join("play.txt"))?;
    let tail = script
        .split_once("shot a12-office-2027")
        .ok_or("Spielskript")?
        .1;
    let short = root.join("poc-play.txt");
    fs::write(
        &short,
        format!(
            "{}shot office-next\n{}",
            script.split_once("shot a07-").ok_or("Spielskript")?.0,
            tail
        ),
    )?;
    for side in ["ref", "poc"] {
        check(&mut rows, &format!("UI · Saisonwechsel · {side}"), || {
            let file = if side == "ref" {
                for k in ["PIC", "SOUND", "TORE"] {
                    copy_dir(&old.join(k), &f.join(k))?
                }
                for k in ["BMMAIN.EXE", "BMINTRO.EXE", "BMLOADER.EXE"] {
                    fs::copy(old.join(k), f.join(k))?;
                }
                run_ui(&root, side, "de", &bin.join("play.txt"), "mod2026")?;
                f.join("PLAYTHRU.MAN")
            } else {
                run_ui(&root, side, "de", &short, "mod2026")?;
                p.join("saves/mod2026/PLAYTHRU.MAN")
            };
            let year = save_year(&file)?;
            if year != 2027 {
                return Err(format!("Jahr {year} statt 2027").into());
            }
            Ok(ok("PLAYTHRU.MAN · 2027/28"))
        });
    }
    let office = root.join("office-save.txt");
    fs::write(
        &office,
        format!(
            "{}\n{}",
            fs::read_to_string(bin.join("office.txt"))?,
            tail.replace("playthru", "qatest")
        ),
    )?;
    let mut shots = vec![];
    for lang in ["de", "en", "it"] {
        check(
            &mut rows,
            &format!("HD ohne Classic · Büro und Spielstand · {lang}"),
            || {
                let save = p.join("saves/mod2026/QATEST.MAN");
                if save.exists() {
                    fs::remove_file(&save)?;
                }
                let dir = run_ui(&root, "poc", lang, &office, "mod2026")?;
                if save_year(&save)? != 2026 {
                    return Err("Karrierejahr".into());
                }
                let shot = fs::read(dir.join("r02-options.png"))?;
                if shots.contains(&shot) {
                    return Err("Gleiches Optionsbild wie bei anderer Sprache".into());
                }
                shots.push(shot);
                Ok(ok("Neues Spiel · Optionen · Büro · Speichern"))
            },
        );
    }
    check(
        &mut rows,
        "Classic · Grafik und Vereinsdaten importieren",
        || {
            worker(
                &p,
                &["poc-import", dos.to_str().unwrap(), "--clubs"],
                &[],
                &root.join("import.log"),
            )?;
            let prefs = bmp_formats::preferences::Ini::read(&p)?;
            let chosen = prefs.get("Assets", "classic").unwrap_or_default();
            if !chosen.starts_with("classic-") || !chosen.trim().ends_with(".zip") {
                return Err("Classic-Archiv inaktiv".into());
            }
            worker(
                &p,
                &["poc-assets", "check", chosen.trim()],
                &[],
                &root.join("classic-check.log"),
            )?;
            worker(&p, &["poc-check", "mod2026"], &[], &root.join("check.log"))?;
            Ok(ok("Originalquelle ausschließlich lesend verwendet"))
        },
    );
    check(
        &mut rows,
        "Importierte Karriere · generisches Stadion · Paketwechsel",
        || {
            let packages = p.join("data/packages");
            let id = fs::read_dir(&packages)?
                .flatten()
                .map(|e| e.path())
                .find(|e| {
                    e.extension().is_some_and(|s| s == "bmpdata")
                        && e.file_stem().unwrap().to_string_lossy().starts_with("bmp-")
                })
                .ok_or("Kein Classic-Paket")?;
            let id = id.file_stem().unwrap().to_str().unwrap();
            let original = p.join("saves/mod2026/QATEST.MAN");
            let previous = fs::read(&original)?;
            let d = probe(&root, "poc", "classic", 0, 1, 1, id, None)?;
            if !p.join("generic.png").exists() {
                return Err("Kein Ersatzstadion".into());
            }
            let summary: V = serde_json::from_str(
                &BufReader::new(File::open(d.join("trace.jsonl"))?)
                    .lines()
                    .last()
                    .ok_or("Leere Karriere")??,
            )?;
            if summary["seasons"] != 1 {
                return Err("Saison nicht beendet".into());
            }
            pack(&d)?;
            run_ui(&root, "poc", "de", &office, id)?;
            let other = p.join("saves").join(id).join("QATEST.MAN");
            if save_year(&other)? != 2026
                || fs::read(&other)? == previous
                || fs::read(&original)? != previous
            {
                return Err("Pakettrennung".into());
            }
            worker(&p, &["poc-check", "mod2026"], &[], &root.join("return.log"))?;
            Ok(ok(&format!("{id} · 1 Saison · zwei getrennte Spielstände")))
        },
    );
    if p.join("generic.png").exists() {
        fs::copy(p.join("generic.png"), root.join("generic.png"))?;
    }
    // Both directories were exclusively created by this run. Keep reports and test saves only.
    for d in [&p, &f] {
        if !d.starts_with(&root) || d.parent() != Some(root.as_path()) || d.is_symlink() {
            return Err("Ungültiges Testverzeichnis".into());
        }
        fs::remove_dir_all(d)?;
    }
    let passed = report(&root, &build, &rows)?;
    println!("{}", root.join("index.html").display());
    if !env::args().any(|a| a == "--no-open") {
        let _ = Command::new("explorer.exe")
            .arg(root.join("index.html"))
            .spawn();
    }
    Ok(passed)
}
fn main() {
    match suite() {
        Ok(true) => (),
        Ok(false) => std::process::exit(1),
        Err(e) => {
            eprintln!("QA abgebrochen: {e}");
            if let Ok(path) = env::current_exe() {
                let log = path.with_file_name("Startfehler.txt");
                let _ = fs::write(
                    &log,
                    format!("QA abgebrochen: {e}\nEingabepfade in README.md prüfen."),
                );
                if !env::args().any(|a| a == "--no-open") {
                    let _ = Command::new("notepad.exe").arg(log).spawn();
                }
            }
            std::process::exit(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regression_guard() -> R<()> {
        let sandbox = env::temp_dir().join(format!(
            "bmp-qa-negative-{}",
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        ));
        fs::create_dir(&sandbox)?;
        let a = sandbox.join("left");
        let b = sandbox.join("right");
        for d in [&a, &b] {
            fs::create_dir(d)?;
            fs::write(d.join("states.bin"), [2, 0, 0, 0, 8, 7, 2, 0, 0, 0, 9, 3])?;
        }
        assert_eq!(
            affected_club(
                &json!({"tables":[[1]]}),
                &json!(["A", "B"]),
                ".tables[0][2]"
            ),
            "B"
        );
        let trace = |x: usize, y: usize| {
            format!(
                "{}\n{}\n",
                json!({"event":"match","day":20,"tables":[[0,x]]}),
                json!({"event":"office","day":21,"rng":y})
            )
        };
        fs::write(a.join("trace.jsonl"), trace(3, 10))?;
        fs::write(b.join("trace.jsonl"), trace(1, 11))?;
        let bad = compare(&a, &b, 1)?;
        assert_eq!(bad["status"], "diff");
        assert_eq!(bad["different"], 2);
        assert_eq!(bad["first"]["day"], 20);
        assert_eq!(
            bad["first"]["change"],
            json!({"field":".tables[0][1]","expected":3,"actual":1})
        );
        fs::write(b.join("trace.jsonl"), trace(3, 10))?;
        assert_eq!(compare(&a, &b, 1)?["status"], "blocked");
        fs::write(b.join("states.bin"), [2, 0, 0, 0, 8, 6, 2, 0, 0, 0, 9, 3])?;
        assert_eq!(compare(&a, &b, 1)?["raw"]["offset"], 1);
        fs::write(b.join("states.bin"), [2, 0, 0, 0, 8])?;
        assert!(compare(&a, &b, 1).is_err());
        pack(&a)?;
        let mut zip = zip::ZipArchive::new(File::open(a.join("details.zip"))?)?;
        let mut bytes = vec![];
        zip.by_name("states.xor")?.read_to_end(&mut bytes)?;
        assert_eq!(bytes, [2, 0, 0, 0, 8, 7, 2, 0, 0, 0, 1, 4]);
        drop(zip);
        fs::remove_dir_all(sandbox)?;
        Ok(())
    }
}
