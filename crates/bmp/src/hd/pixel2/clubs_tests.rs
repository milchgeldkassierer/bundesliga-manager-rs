use super::*;
#[test]
fn manager_uses_finished_capacity_only() {
    let mut m = MatchContext {
        home_id: Some(0),
        home_control: Control::Manager,
        condition: Some(1),
        attendance: Some(45000),
        ..Default::default()
    };
    assert_eq!(m.venue().club, None);
    for (n, id) in [(0, None), (53999, None), (54000, Some(0)), (90000, Some(0))] {
        m.capacity = Some(n);
        assert_eq!(m.venue().club, id);
    }
    assert_eq!(m.venue().fill, 50);
    assert_eq!(m.venue().condition, 0);
    m.reference_capacity = Some(90001);
    assert_eq!(m.venue().club, Some(0));
    m.reference_capacity = Some(0);
    assert_eq!(m.venue().club, Some(0));
    m.home_control = Control::Unknown;
    assert_eq!(m.venue().club, None);
}
#[test]
fn stable_fixture_and_neutral_priority() {
    let mut m = MatchContext {
        home_id: Some(65),
        home_control: Control::Ai,
        condition: Some(1),
        ..Default::default()
    };
    assert_eq!(m.grade(), 6);
    assert_eq!(m.venue().club, Some(65));
    m.ai_condition_mode = AiCondition::DrawPerFixture;
    let mut grades = HashSet::new();
    for seed in 0..128 {
        m.seed = seed;
        grades.insert(m.grade());
        assert_eq!(
            m.for_chance(11, 0, true).grade(),
            m.for_chance(11, 1, false).grade()
        );
    }
    assert_eq!(grades.len(), 6);
    m.final_match = true;
    m.condition = None;
    let f = m.for_chance(10, 0, true).venue();
    assert_eq!(f.club, None);
    assert_eq!(f.condition, 2);
    assert_eq!(f.profile().unwrap().name, "Olympiastadion");
    m.final_match = false;
    m.home_id = Some(199);
    assert_eq!(m.venue().club, None);
}
#[test]
fn invalid_entries_are_isolated() {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!("stadiontest-{}.zip", std::process::id()));
    let mut w = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (name, data) in [
        (
            "info.json",
            r#"{"format":"bmp-stadiums","version":1,"clubs":[{"club_id":0,"venue_id":"x","reference_capacity":1},{"club_id":0,"venue_id":"x","reference_capacity":1},{"club_id":1,"venue_id":"x","reference_capacity":2,"unlock_capacity":1},{"club_id":2,"venue_id":"bad","reference_capacity":1},{"club_id":3,"venue_id":"missing","reference_capacity":1}],"finals":[]}"#,
        ),
        (
            "venues/x.json",
            r#"{"name":"X","architecture":"track","seat":"00aabb","steel":"ffffff","accent":"123456","turf":1}"#,
        ),
        (
            "venues/bad.json",
            r#"{"name":"X","architecture":"track","seat":"00aabb","steel":"ffffff","accent":"123456","turf":1,"layers":[{"kind":"rect","x":0,"x2":1279,"y":0,"y2":142,"color":"ff0000"}]}"#,
        ),
    ] {
        w.start_file(name, zip::write::FileOptions::default())
            .unwrap();
        w.write_all(data.as_bytes()).unwrap();
    }
    drop(w.finish().unwrap());
    let db = load(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(db.len(), 1);
    assert_eq!(db[&1].club.as_ref().unwrap().unlock_capacity, Some(1));
    assert!(load(&path).is_none());
}

#[test]
fn shipped_clubs_and_neutral_venues() {
    for id in (0..64).chain([65]) {
        let mut ctx = MatchContext {
            home_id: Some(id),
            home_control: Control::Manager,
            capacity: Some(53_999),
            ..Default::default()
        };
        assert_eq!(ctx.venue().club, None);
        ctx.capacity = Some(54_000);
        assert_eq!(ctx.venue().club, Some(id));
        assert!(ctx.venue().profile().is_some());
        ctx.capacity = Some(100);
        ctx.home_control = Control::Ai;
        assert_eq!(ctx.venue().club, Some(id));
    }
    for comp in 10..=13 {
        let ctx = MatchContext {
            final_match: true,
            ..Default::default()
        };
        assert!(ctx.for_chance(comp, 0, true).venue().profile().is_some());
    }
}
