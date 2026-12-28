use super::*;
fn template(name: &str) -> Result<Package> {
    Package::open(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/packages")
            .join(format!("{name}.bmpdata")),
    )
}
#[test]
fn roundtrip_all_leagues() -> Result<()> {
    for id in [
        "bundesliga-26-27",
        "england-2026",
        "italien-2026",
        "frankreich-2026",
        "spanien-2026",
    ] {
        let p = template(id)?;
        let csv = tables::export(&p, 1)?;
        let (q, _) = tables::replace_squads(&p, &csv, true, Lang::DE)?;
        assert_eq!(p.json("squads.json")?, q.json("squads.json")?, "{id}");
    }
    Ok(())
}
#[test]
fn full_rosters_are_atomic() -> Result<()> {
    let p = template("bundesliga-26-27")?;
    let orig = p.json("squads.json")?;
    let data = "slot;index;name;position;market_value_eur;birth_date;age;foot\n0;1;B;AB;0;;25;L\n0;0;\"MÜLLER; A\";TW;130000;2001-01-30;;L+R\n63;0;C;ST;;;;R\n";
    let (q, log) = tables::replace_squads(&p, data.as_bytes(), false, Lang::DE)?;
    assert!(log.contains("20 → 2"));
    let squads = q.json("squads.json")?;
    assert_eq!(players(&squads, 0).len(), 2);
    assert_eq!(players(&squads, 0)[0]["name"], "MÜLLER; A");
    assert_eq!(players(&squads, 0)[1]["age"], 25);
    assert_eq!(squads[1], orig[1]);
    assert_eq!(players(&squads, 63).len(), 1);
    assert!(tables::replace_squads(&p, data.as_bytes(), true, Lang::DE).is_err());
    for bad in [
        "slot;name\n",
        "slot;name\n64;A",
        "slot;name;index\n0;A;1",
        "slot;name;index\n0;A;0\n0;B;0",
        "slot;name\n0;A\n1;",
        "slot;name;age\n0;A;12",
        "slot;name;birth_date\n1;A;2003-02-29",
        "slot;name;foot\n1;A;X",
        "slot;name;position\n2;A;BAD",
        "slot;name;market_value_eur\n1;A;-1",
        "slot;name\n0;012345678901234567890123456",
        "slot;name;bad\n0;A;3",
    ] {
        assert!(
            tables::replace_squads(&p, bad.as_bytes(), false, Lang::DE).is_err(),
            "{bad}"
        );
    }
    assert!(
        tables::replace_squads(
            &p,
            format!("slot;name\n{}", "1;X\n".repeat(21)).as_bytes(),
            false,
            Lang::DE
        )
        .is_err()
    );
    assert_eq!(orig, p.json("squads.json")?);
    Ok(())
}
#[test]
fn wizard_detached_and_playable() -> Result<()> {
    let p = template("bundesliga-26-27")?;
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut w = Wizard::new(&p)?;
    for bad in [
        "../escape",
        "mod2026",
        "bundesliga-26-27",
        "aux",
        "test liga",
        "",
    ] {
        assert!(target(root, bad).is_err());
    }
    w.id = "wizard-26".into();
    w.name = "Test Liga".into();
    w.desc[1] = "New teams".into();
    let dst = w.identify(root)?;
    let mut csv = String::from("name;slot;position\n");
    for i in 0..64 {
        for j in 0..19 {
            csv.push_str(&format!(
                "TEST{i}-{j};{i};{}\n",
                if j == 0 { "TW" } else { "ST" }
            ));
        }
    }
    w.draft = tables::replace_squads(&w.draft, csv.as_bytes(), true, Lang::DE)?.0;
    assert!(!dst.exists());
    assert_eq!(p.id(), "mod2026");
    let ctx = egui::Context::default();
    theme::apply_theme(&ctx);
    let mut dialogs = DialogManager::default();
    let file = root.join("one.csv");
    fs::write(&file, b"slot;name\n1;KEEPER\n1;FORWARD\n")?;
    w.studio.receive(
        &mut w.draft,
        DialogResult {
            kind: DialogKind::PickFile {
                tag: "studio_teams".into(),
                exts: vec![],
            },
            path: file,
        },
        Lang::DE,
    )?;
    let (review, _) = w.studio.pending.take().unwrap();
    let mut copy = w.draft.clone();
    review.apply(&mut copy);
    assert_eq!(players(&copy.json("squads.json")?, 1).len(), 2);
    assert_eq!(players(&w.draft.json("squads.json")?, 1).len(), 19);
    for page in 0..6 {
        w.step = page;
        let _ = ctx.run(Default::default(), |ctx| {
            assert!(matches!(
                w.run(ctx, root, Lang::DE, &mut dialogs, &mut None),
                Outcome::Stay
            ));
        });
        assert!(w.err.is_empty(), "{}", w.err);
    }
    if let Some(dir) = std::env::var_os("BMP_EDITOR_TEST_ROOT") {
        sandbox(Path::new(&dir), &w.draft, false, None)?;
    }
    w.draft.write_copy(&dst, w.draft.id(), w.draft.name())?;
    let q = Package::open(&dst)?;
    q.validate()?;
    assert!(w.identify(root).is_err());
    assert!(w.draft.write_copy(&dst, "wizard-26", "Test").is_err());
    assert_eq!(q.manifest["description"]["en"], "New teams");
    assert_eq!(
        q.json("squads.json")?[63]["players"][18]["name"],
        "TEST63-18"
    );
    Ok(())
}

#[test]
fn fictional_draft_without_installed_packages() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    for path in ["assets/HD", "data/texts"] {
        std::fs::create_dir_all(root.join(path))?;
    }
    assert!(discover_all(root)?.is_empty());
    let mut w = Wizard::without_template(Lang::DE)?;
    assert!(w.id.is_empty() && w.name.is_empty());
    assert_eq!(w.draft.manifest["dataFormatVersion"], crate::compat::FORMAT);
    assert_eq!(w.draft.manifest["minBmpVersion"], crate::compat::BASE);
    assert_eq!(w.draft.json("clubs.json")?.as_array().unwrap().len(), 64);
    assert_eq!(w.draft.json("foreign.json")?.as_array().unwrap().len(), 136);
    let mut unique = std::collections::BTreeSet::new();
    for key in ["league", "cup", "champions", "conference", "europa"] {
        let raw = &w.draft.entries[&format!("presentation/trophies/{key}.webp")];
        let img = image::load_from_memory(raw)?.to_rgba8();
        assert_eq!(img.height(), 512);
        assert!(img.width() <= img.height());
        assert!(img.pixels().any(|p| p[3] == 0) && img.pixels().any(|p| p[3] == 255));
        assert!(unique.insert(crc32fast::hash(raw)));
    }
    w.id = "new-fiction".into();
    w.name = "Testliga".into();
    let dst = w.identify(root)?;
    assert!(!root.join("data/packages").exists());
    if let Some(game) = std::env::var_os("BMP_EDITOR_TEST_ROOT") {
        sandbox(Path::new(&game), &w.draft, false, None)?;
    }
    w.draft.write_copy(&dst, &w.id, &w.name)?;
    assert_eq!(discover_all(root)?.len(), 1);
    let saved = Package::open(&dst)?;
    saved.validate()?;
    assert_eq!(saved.name(), "Testliga");
    assert_eq!(Package::fictional()?.id(), "fiktiv-2026");
    Ok(())
}
