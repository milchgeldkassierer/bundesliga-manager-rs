use super::*;
fn sample() -> Scene {
    let mut objects = [tore::SceneObject::default(); 27];
    objects[1].sprite = 142;
    Scene {
        sound_frames: [0, 1, 2, 255],
        last_frame: 2,
        frames: vec![
            Frame {
                camera_x: 12,
                camera_y: 7,
                objects
            };
            3
        ],
        author: vec![],
        trailing: vec![],
    }
}
#[test]
fn sound_sync() {
    let mut s = sample();
    analysis::shift_sounds(&mut s, 1, true);
    assert_eq!(s.sound_frames, [0, 2, 3, 255]);
    analysis::shift_sounds(&mut s, 2, false);
    assert_eq!(s.sound_frames, [0, 255, 3, 255]);
    let mut s = sample();
    analysis::shift_sounds(&mut s, 0, false);
    assert_eq!(s.sound_frames, [255, 0, 1, 255]);
}
#[test]
fn ball_jump_excludes_pan_and_missing_frames() {
    let mut s = sample();
    s.frames[1].camera_x = 80;
    s.frames[2].objects[1].x = 30;
    assert_eq!(analysis::steps(&s), [None, Some(0.), Some(30.)]);
    s.frames[1].objects[1].sprite = 145;
    assert_eq!(analysis::steps(&s), [None, None, None]);
}

#[test]
fn camera_and_actor_alignment() {
    let mut sc = sample();
    sc.frames[0].objects[0].x = 110;
    sc.frames[0].objects[1].x = 123;
    let f = sc.frames[0].clone();
    tore::mirror_scene(&mut sc, true);
    assert_eq!(
        analysis::camera(&f, true, true),
        analysis::camera(&sc.frames[0], false, true)
    );
    for i in [0, 1] {
        assert_eq!(
            analysis::center(&f.objects[i], true),
            analysis::center(&sc.frames[0].objects[i], false)
        );
    }
}
#[test]
fn shipped_pool_and_preview() -> Result<()> {
    let Some(dir) = std::env::var_os("BMP_EDITOR_TEST_ROOT") else {
        return Ok(());
    };
    let root = Path::new(&dir);
    let mut ed = SceneEditorState::default();
    ed.load_for_root(root)?;
    assert_eq!(ed.analysis.pool.valid, 94);
    assert_eq!(ed.analysis.pool.frames, 4167);
    let p = Package::open(&root.join("data/packages/bundesliga-26-27.bmpdata"))?;
    ed.preview.sync(Some(&p));
    assert!(ed.preview.pack.names().count() >= 64);
    assert!(ed.preview.colours(0, 1).is_some());
    let ctx = egui::Context::default();
    theme::apply_theme(&ctx);
    ed.analysis.ghosts = true;
    ed.analysis.film = true;
    for i in 0..ed.scene_names.len() {
        ed.selected_scene = i;
        ed.open_selected()?;
        ed.mirror = i % 2 == 1;
        ed.frame_idx = 1;
        ed.preview.pack.clone().render(|| ed.ensure_rendered(&ctx));
        assert_eq!(ed.preview.ghosts.len(), 2);
        let pb = ed.playback.as_ref().unwrap();
        assert_eq!(pb.tracks().len(), ed.current.as_ref().unwrap().frames.len());
        assert!(ed.preview.ghosts[0].size() == [728, 384]);
        ed.stage_current()?;
        assert!(!ed.dirty);
    }
    for (i, l) in [Lang::DE, Lang::EN, Lang::IT].into_iter().enumerate() {
        ed.view_layout = i;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ed.ui(ui, l, root, Some(&p)).unwrap();
                });
            },
        );
        assert!(!ed.dirty);
    }
    assert!(!ed.analysis.stills.is_empty());
    let q = Package::open(&root.join("data/packages/england-2026.bmpdata"))?;
    assert!(ed.preview.sync(Some(&q)));
    assert!(ed.preview.pack.names().next().is_none());
    assert_eq!(ed.build_venue().club, None);
    Ok(())
}
#[test]
fn classic_import_preview() -> Result<()> {
    let Some(path) = std::env::var_os("BMP_EDITOR_CLASSIC_TEST") else {
        return Ok(());
    };
    let stage = ClassicStage::from_classic_zip(Path::new(&path)).unwrap();
    let entries = read_zip_entries(&fs::read(path)?)?;
    let sc = tore::parse_scene(&entries["scenes/2.T"])?;
    let pixels = stage.render_rgba(&sc, 0, true, scene_kits::row_colours(0, 1));
    assert_eq!(pixels.len(), 182 * 96 * 4);
    assert!(pixels.chunks_exact(4).any(|p| p[1] > p[0]));
    Ok(())
}
