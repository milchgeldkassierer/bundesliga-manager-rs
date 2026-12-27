use super::*;
#[test]
fn format_and_workshop() -> Result<()> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/packages/bundesliga-26-27.bmpdata");
    let mut p = Package::open(&path)?;
    let mut studio = Studio::default();
    studio.start(&p);
    let original = read_package_crest(&p, 0)?.1;
    let kits = p.json("kits.json")?;
    let squads = p.json("squads.json")?;
    let stadium = |p: &Package, slot| -> Result<String> {
        Ok(StadiumArchive::from_package(p)?
            .unwrap()
            .info
            .clubs
            .into_iter()
            .find(|r| r.club_id == slot)
            .unwrap()
            .venue_id)
    };
    let first = stadium(&p, 0)?;
    swap(&mut p, 0, 20)?;
    studio.track(&p);
    assert_eq!(read_package_crest(&p, 20)?.1, original);
    assert_eq!(stadium(&p, 20)?, first);
    assert_eq!(p.json("kits.json")?[20]["home"], kits[0]["home"]);
    assert_eq!(p.json("squads.json")?[20]["players"], squads[0]["players"]);
    p.validate()?;
    if let Some(root) = std::env::var_os("BMP_EDITOR_TEST_ROOT") {
        let (_, img) = sandbox(Path::new(&root), &p, false, Some((2, "CUP".into(), false)))?;
        assert_eq!(img.unwrap().dimensions(), (960, 720));
    }
    studio.navigate(&mut p, true);
    assert_eq!(p.json("kits.json")?, kits);
    studio.navigate(&mut p, false);
    assert_eq!(read_package_crest(&p, 20)?.1, original);
    for i in 0..6 {
        let csv = tables::export(&p, i)?;
        let (q, _) = tables::import(&p, i, &csv)?;
        assert_eq!(q.entries, p.entries)
    }
    let rows = b"slot;name;stadium.name;stadium.capacity\n0;TEST;Stadion;9000\n";
    let (q, _) = tables::import(&p, 0, rows)?;
    assert_eq!(q.json("clubs.json")?[0]["name"], "TEST");
    assert_eq!(q.json("kits.json")?[0]["name"], "TEST");
    assert!(
        tables::import(
            &p,
            0,
            b"slot;name;stadium.name;stadium.capacity\n0;A;B;100\n0;C;D;10"
        )
        .is_err()
    );
    let mut s = squads.clone();
    transfer(&mut s, (0, 0), 1, Some(0))?;
    assert_eq!(s[1]["players"][0], squads[0]["players"][0]);
    s[1]["players"] = json!([]);
    transfer(&mut s, (0, 0), 1, None)?;
    assert_eq!(players(&s, 1).len(), 1);
    s[1]["players"] = json!(vec![json!({}); 20]);
    let orig = s.clone();
    assert!(transfer(&mut s, (0, 0), 1, None).is_err());
    assert_eq!(s, orig);
    audit(&p, Lang::DE)?;
    Ok(())
}
#[test]
fn render_workshop_pages() -> Result<()> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/packages/bundesliga-26-27.bmpdata");
    let mut p = Package::open(&path)?;
    let mut studio = Studio::default();
    studio.start(&p);
    let ctx = egui::Context::default();
    let mut dialog = DialogManager::default();
    for page in 0..7 {
        studio.page = page;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                studio
                    .ui(
                        ui,
                        Lang::DE,
                        Path::new("."),
                        &mut p,
                        &mut 0,
                        &mut dialog,
                        &mut None,
                    )
                    .unwrap()
            });
        });
    }
    assert!(!p.dirty);
    Ok(())
}
