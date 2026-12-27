use super::{archive::*, file, media};
use bmp_formats::{
    cp,
    font::{FontId, FontSet, decode_cp437},
    mana::ManaDat,
    tore, vga,
};
use bmp_game::mod2026 as m;
use serde_json::{Value, json};
use std::{fs, path::{Path, PathBuf}};

pub fn validate(files: &Files) -> Result<()> {
    if get(files, "format")? != b"bmp-classic/1" {
        return Err("unknown Classic format".into());
    }
    for id in FontId::ALL {
        get(files, id.name())?;
    }
    media::fonts(files)?;
    get(files, "palette.rgb6")?;
    media::palette(files)?;
    for n in 0..230 {
        if let Some(size) = media::layout(n) {
            let pic = vga::parse(get(files, &format!("images/{n}.vga"))?)?;
            if (pic.width, pic.height) != size && !(n == 0 && (pic.width,pic.height) == (1229,40)) {
                return Err(format!("invalid dimensions: {n}").into());
            }
        }
    }
    for (n, _) in cp::CP_PICTURES {
        if get(files, &format!("screens/{n}.idx"))?.len() != 76800 {
            return Err("invalid screen".into());
        }
    }
    Ok(())
}
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Art,
    Clubs,
    Both,
}

pub struct Imported {
    pub classic: Option<String>,
    pub package: Option<PathBuf>,
}

pub fn convert(root: &Path, chosen: &Path, mode: Mode, scenes: bool) -> Result<Imported> {
    if !chosen.is_file() && !chosen.is_dir() {
        return Err(format!("Quelle nicht gefunden: {}", chosen.display()).into());
    }
    let base = if chosen.is_dir() {
        chosen
    } else {
        chosen.parent().ok_or("invalid path")?
    };
    let src = if base.join("PIC").is_dir() || base.join("BMMAIN.EXE").is_file() {
        base.to_path_buf()
    } else {
        base.join("data")
    };
    if !src.join("PIC").is_dir() {
        return Err(format!("Kein BMP-Datenordner mit PIC gefunden: {}", base.display()).into());
    }
    if scenes && (mode == Mode::Clubs || !src.join("TORE/ANZAHL").is_file()) {
        return Err("Classic-Szenen erfordern Grafikimport und TORE/ANZAHL".into());
    }
    let club_data = if mode != Mode::Art {
        Some(club_pack(root, &src)?)
    } else {
        None
    };
    let archive = if mode != Mode::Clubs {
        Some(super::library::put(root, &artwork(&src)?)?)
    } else {
        None
    };
    let package = club_data.as_ref().map(|(id,_)| file(root, id));
    if let Some((id, data)) = club_data {
        let path = file(root, &id);
        if path.exists() {
            let existing = read(&path)?;
            // A previous import may still store its crest pixels as VGA.
            let mut canonical = existing.clone();
            for n in 80..144 {
                if let Some(pic) = canonical.remove(&format!("crests/{n}.vga")) {
                    let key = format!("crests/{n}.png");
                    let png = get(&data, &key)?;
                    if vga::parse(&pic)?.pixels != super::bundle::indices(png, 38, 38)? {
                        return Err("Abweichende Vereinswappen".into());
                    }
                    canonical.insert(key, png.to_vec());
                }
            }
            // The compact v2 rules omit redundant derived fields. Compare
            // equivalent old imports without replacing the user's archive.
            let mut older: Value = serde_json::from_slice(get(&canonical, "competitions.json")?)?;
            let newer: Value = serde_json::from_slice(get(&data, "competitions.json")?)?;
            if older["formatVersion"] == 1 && newer["formatVersion"] == 2
                && m::competitions::rules(&older)? == m::competitions::rules(&newer)? {
                older["formatVersion"]=json!(2);
                older.as_object_mut().unwrap().remove("playoffs");
                for i in 0..3 {
                    let league=older["leagues"][i].as_object_mut().unwrap();
                    for key in ["firstSlot","matchdays","directPromotion"] {league.remove(key);}
                    league.insert("relegationPlayoff".into(),newer["leagues"][i]["relegationPlayoff"].clone());
                }
                for key in ["firstSlot","teamCount","directPromotion"] {
                    older["pool"].as_object_mut().ok_or("invalid pool")?.remove(key);
                }
                if older==newer {
                    canonical.insert("competitions.json".into(),get(&data,"competitions.json")?.to_vec());
                }
            }
            if canonical != data {
                return Err(format!(
                    "Datenpaket {id} existiert mit abweichenden Daten und wurde beibehalten."
                )
                .into());
            }
        } else {
            write(&path, data)?;
        }
    }
    if let Some(name) = &archive {
        super::library::set(root, name)?;
    }
    if scenes {
        super::library::action(root, "classic-scenes", "")?;
    }
    Ok(Imported { classic: archive, package })
}
fn artwork(src: &Path) -> Result<Files> {
    let mut files = Files::new();
    files.insert("format".into(), b"bmp-classic/1".to_vec());
    let fonts = FontSet::load(&src)?;
    for id in FontId::ALL {
        let f = fonts.get(id);
        let mut bytes = vec![f.descent as u8];
        for g in &f.glyphs {
            bytes.push(g.width);
            bytes.extend(&g.bits);
        }
        files.insert(id.name().into(), bytes);
    }
    files.insert("palette.rgb6".into(), m::mod_palette(&src)?.ok_or("1.PAL")?);
    for n in 0..230 {
        if media::layout(n).is_none() && !(144..=147).contains(&n) {
            continue;
        }
        let bytes = match n {
            3 => m::mod_icon_sheet(&src)?.ok_or("3.VGA")?,
            _ => fs::read(src.join(format!("PIC/{n}.VGA"))).map_err(|e| format!("{n}.VGA: {e}"))?,
        };
        let pic = vga::parse(&bytes)?;
        files.insert(format!("images/{n}.vga"), vga::encode(&pic));
    }
    for (n, _) in cp::CP_PICTURES {
        let pic = cp::decode(&fs::read(src.join(format!("PIC/{n}.CP")))?)?;
        files.insert(format!("screens/{n}.idx"), pic.pixels);
    }
    let dir = src.join("TORE");
    if dir.join("ANZAHL").try_exists()? {
        let raw = fs::read(dir.join("ANZAHL"))?;
        let count = tore::parse_anzahl(&raw)?;
        for (suffix, last) in [
            ("", i32::from(count.max_scene)),
            ("E", count.e_count),
            ("J", count.j_count),
        ] {
            if !(0..=127).contains(&last) {
                return Err("invalid scene count".into());
            }
            for n in 2..=last {
                for tag in ["T", "V"] {
                    let name = format!("{n}.{tag}{suffix}");
                    let scene = tore::parse_scene(
                        &fs::read(dir.join(&name)).map_err(|e| format!("{name}: {e}"))?,
                    )?;
                    files.insert(format!("scenes/{name}"), scene.to_bytes());
                }
            }
        }
        files.insert("scenes/ANZAHL".into(), raw);
    }
    validate(&files)?;
    Ok(files)
}

fn club_pack(root: &Path, src: &Path) -> Result<(String, Files)> {
    let pal = m::mod_palette(src)?.ok_or("1.PAL")?;
    let mut mana = ManaDat::parse(&fs::read(src.join("MANA.DAT"))?)?;
    let template = super::dialogs::packages(root)?
        .into_iter()
        .filter(|p| !p.2)
        .min_by_key(|p| p.0 != "mod2026")
        .ok_or("Kein Basispaket für den Import gefunden")?;
    let mut files = read(&file(root, &template.0))?;
    let profile: Value = serde_json::from_slice(get(&files, "competitions.json")?)?;
    let layout=m::competitions::rules(&profile)?;
    let template_foreign: Vec<Value> = serde_json::from_slice(get(&files, "foreign.json")?)?;
    if template_foreign.len() != 136 {
        return Err("invalid template foreign.json".into());
    }
    files.remove("Wappen.zip");
    files.remove("Stadien.zip");
    let mut clubs = vec![];
    let mut squads = vec![];
    let mut foreign = vec![];
    let mut hash = crc32fast::Hasher::new();
    hash.update(&mana.to_bytes());
    if layout != bmp_game::league_layout::MOD2026 {
        hash.update(&layout.team_count);
        hash.update(&layout.relegated_directly);
        hash.update(&layout.relegation_playoff.map(u8::from));
    }
    for (slot, record) in mana.clubs.iter().enumerate() {
        let name = decode_cp437(record.name_bytes());
        if slot >= 64 {
            let seed = &template_foreign[slot - 64];
            foreign.push(
                json!({"slot":slot,"name":name,"strength":mana.strength[slot][0],
                "country":seed["country"],"competition":seed["competition"]}),
            );
            continue;
        }
        let league = match (0..3).find(|&t|layout.team_ids(t).contains(&(slot as u8))) {
            Some(t) => &profile["leagues"][t]["id"],
            None => &profile["pool"]["id"],
        };
        let crest = 80 + slot;
        let original = mana.crest[slot];
        let pic = vga::parse(&fs::read(src.join(format!("PIC/{original}.VGA")))?)?;
        if (pic.width, pic.height) != (38, 38) {
            return Err("invalid crest".into());
        }
        hash.update(&pic.pixels);
        files.insert(
            format!("crests/{crest}.png"),
            super::bundle::png(38, 38, &pic.pixels, &pal)?,
        );
        mana.crest[slot] = crest as u8;
        clubs.push(json!({"slot":slot,"league":league,"name":name,"crest":crest,
 "previousPoints":mana.points[slot],"previousGoals":mana.goals[slot],"previousRank":mana.rank[slot]}));
        let players: Vec<_> = record
            .players
            .iter()
            .map(|p| json!({"name":decode_cp437(bmp_formats::mana::c_str(p))}))
            .collect();
        squads.push(json!({"slot":slot,"players":players}));
    }
    let id = format!("bmp-{:08x}", hash.finalize());
    let mut manifest: Value = serde_json::from_slice(get(&files, "manifest.json")?)?;
    super::compat::check(&manifest)?;
    super::compat::stamp(&mut manifest);
    manifest["id"] = json!(id);
    manifest["source"] = json!("classic");
    manifest["name"] = json!(format!("BMP Import {}", &id[4..]));
    manifest["crests"] = json!("crests/");
    manifest["stadiums"] = Value::Null;
    for (name, data) in [
        ("manifest", manifest),
        ("clubs", json!(clubs)),
        ("squads", json!(squads)),
        ("foreign", json!(foreign)),
    ] {
        files.insert(format!("{name}.json"), serde_json::to_vec_pretty(&data)?);
    }
    files.insert(
        "strength.json".into(),
        serde_json::to_vec(mana.strength.as_slice())?,
    );
    Ok((id, files))
}
