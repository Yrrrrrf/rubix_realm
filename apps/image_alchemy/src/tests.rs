use super::*;
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use image::{Rgba, RgbaImage};

fn sample() -> Slot {
    Slot::new(
        "sample.png".into(),
        RgbaImage::from_fn(8, 6, |x, y| Rgba([x as u8 * 30, y as u8 * 40, 31, 128])),
    )
}

#[test]
fn layouts_tile_odd_sizes_without_gaps_or_overlaps() {
    for layout in LAYOUTS {
        let mut counts = [0; 17 * 23];
        for rect in layout.rects((17, 23), 0) {
            for y in rect.y..rect.y + rect.h {
                for x in rect.x..rect.x + rect.w {
                    counts[(y * 17 + x) as usize] += 1;
                }
            }
        }
        assert!(counts.iter().all(|&v| v == 1), "{layout:?}");
        for r in layout.rects((17, 23), 256) {
            assert!(r.w > 0 && r.h > 0 && r.x + r.w <= 17 && r.y + r.h <= 23);
        }
    }
}

#[test]
fn shared_original_survives_history_and_branching() {
    let mut board = Board::default();
    board.insert(0, vec![sample()]);
    let mut doc = Document::new("Test".into(), board);
    doc.begin("Invert");
    doc.state.board.slots[0].edit.effect = Effect::Negative;
    assert!(Arc::ptr_eq(
        doc.state.board.slots[0].source.as_ref().unwrap(),
        doc.past[0].board.slots[0].source.as_ref().unwrap()
    ));
    doc.undo();
    assert_eq!(doc.state.board.slots[0].edit.effect, Effect::Natural);
    doc.redo();
    assert_eq!(doc.state.board.slots[0].edit.effect, Effect::Negative);
    doc.undo();
    doc.begin("New branch");
    assert!(doc.future.is_empty());
}

#[test]
fn pixels_rotation_before_and_crop() {
    let mut b = Board::default();
    b.insert(0, vec![sample()]);
    let original = raster::compose(&b, crate::raster::Quality::Export, false);
    assert_eq!(original, b.slots[0].source.as_ref().unwrap().full);
    b.slots[0].edit.effect = Effect::Negative;
    assert_eq!(
        raster::compose(&b, crate::raster::Quality::Export, true),
        original
    );
    assert_eq!(
        raster::compose(&b, crate::raster::Quality::Export, false)[(0, 0)],
        Rgba([255, 255, 224, 128])
    );
    b.size = (6, 8);
    b.slots[0].edit.turns = 1;
    assert_eq!(
        raster::compose(&b, crate::raster::Quality::Export, true),
        image::imageops::rotate90(&original)
    );
    b.size = (4, 6);
    b.slots[0].edit = Edit {
        offset: [-1., 0.],
        ..Default::default()
    };
    assert_eq!(
        raster::compose(&b, crate::raster::Quality::Export, false)[(0, 0)],
        original[(4, 0)]
    );
}

#[test]
fn every_filter_handles_small_images() {
    let mut b = Board::default();
    b.insert(0, vec![sample()]);
    b.size = (1, 1);
    for effect in EFFECTS {
        b.slots[0].edit.effect = effect;
        let out = raster::compose(&b, crate::raster::Quality::Export, false);
        assert_eq!(out[(0, 0)][3], 128, "{effect:?}");
    }
}

#[test]
fn project_round_trip_and_export() {
    let temp = tempfile::tempdir().unwrap();
    let mut board = Board::default();
    board.insert(0, vec![sample(), sample(), sample()]);
    assert_eq!(board.layout, Layout::Right);
    board.size = (71, 39);
    board.gap = 3;
    board.slots[1].edit.tone[1] = 30;
    board.slots[0].edit.effect = Effect::Mono;
    let p = temp.path().join("test.alchemy");
    files::save(&p, &board, true).unwrap();
    let restored = files::open_project(&p).unwrap();
    let expected = raster::compose(&board, crate::raster::Quality::Export, false);
    assert_eq!(
        expected,
        raster::compose(&restored, crate::raster::Quality::Export, false)
    );
    assert_eq!(expected[(0, 0)][3], 0);
    for ext in ["png", "jpg", "webp", "tiff", "bmp"] {
        let path = temp.path().join(format!("test.{ext}"));
        files::save(&path, &restored, false).unwrap();
        let decoded = files::load(&path).unwrap().source.unwrap();
        assert_eq!(decoded.full.dimensions(), board.size);
        if ext == "png" {
            assert_eq!(decoded.full, expected);
        }
    }
    std::fs::write(&p, b"Alchemy1").unwrap();
    assert!(files::open_project(&p).is_err());
    assert!(files::save(&p, &board, false).is_err());
    assert_eq!(std::fs::read(&p).unwrap(), b"Alchemy1");
}

fn click(window: &mut VisualTestContext, name: &'static str) {
    let center = window.debug_bounds(name).unwrap().center();
    window.simulate_click(center, Modifiers::default());
    window.run_until_parked();
}

#[gpui::test]
fn controls_tabs_history_and_fit(cx: &mut TestAppContext) {
    cx.update(gwa_ui::bind_keys);
    let (view, window) = cx.add_window_view(Editor::new);
    window.simulate_resize(size(px(720.), px(680.)));
    window.run_until_parked();
    click(window, "Try a sample");
    click(window, "Edit");
    assert!(window.debug_bounds("Exposure").is_some());
    click(window, "Layout");
    assert!(window.debug_bounds("layout-Nine").is_some());
    window.simulate_resize(size(px(1340.), px(860.)));
    window.run_until_parked();
    view.read_with(window, |s, _| {
        let b = s.viewport.bounds().unwrap();
        assert!(
            (s.viewport.camera.scale * 1200. - f64::from(f32::from(b.size.width)) + 96.).abs() < 2.
        );
    });
    click(window, "layout-Right");
    view.read_with(window, |s, _| {
        assert_eq!(s.state().board.layout, Layout::Right)
    });
    click(window, "Undo");
    view.read_with(window, |s, _| {
        assert_eq!(s.state().board.layout, Layout::Single)
    });
    click(window, "Redo");
    click(window, "+ New");
    view.read_with(window, |s, _| assert_eq!(s.docs.len(), 2));
    window.simulate_keystrokes("ctrl-1");
    window.run_until_parked();
    view.read_with(window, |s, _| {
        assert_eq!(s.state().board.layout, Layout::Right)
    });
    click(window, "Effects");
    click(window, "Sepia");
    view.read_with(window, |s, _| {
        assert_eq!(s.slot().edit.effect, Effect::Sepia)
    });
}

#[gpui::test]
fn open_adjust_save_and_restore(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("sample.png");
    let project = temp.path().join("edit.alchemy");
    let export = temp.path().join("output.png");
    sample().source.unwrap().full.save(&source).unwrap();
    let (view, window) = cx.add_window_view(Editor::new);
    window.simulate_resize(size(px(1340.), px(860.)));
    window.run_until_parked();
    click(window, "Open…");
    window.simulate_path_prompt_response(|_| Some(vec![source]));
    window.run_until_parked();
    view.read_with(window, |s, _| assert_eq!(s.state().board.size, (8, 6)));
    let bar = window.debug_bounds("Brightness").unwrap();
    let mut pos = bar.center();
    pos.x += bar.size.width * 0.25;
    window.simulate_click(pos, Modifiers::default());
    window.run_until_parked();
    view.read_with(window, |s, _| {
        assert_eq!(s.slot().edit.tone[1], 50);
        assert!(s.slider.is_none());
    });
    click(window, "Save project");
    window.simulate_new_path_selection(|_| Some(project.clone()));
    window.run_until_parked();
    assert!(project.exists());
    click(window, "+ New");
    click(window, "Open…");
    window.simulate_path_prompt_response(|_| Some(vec![project]));
    window.run_until_parked();
    view.read_with(window, |s, _| assert_eq!(s.slot().edit.tone[1], 50));
    click(window, "Export…");
    click(window, "Choose location…");
    window.simulate_new_path_selection(|_| Some(export.clone()));
    window.run_until_parked();
    assert_eq!(
        image::open(export).unwrap().to_rgba8()[(0, 0)],
        Rgba([50, 50, 81, 128])
    );
}

#[gpui::test]
fn guided_edit_and_safe_open(cx: &mut TestAppContext) {
    cx.update(gwa_ui::bind_keys);
    let (view, w) = cx.add_window_view(Editor::new);
    w.simulate_resize(size(px(1280.), px(800.)));
    w.run_until_parked();
    click(w, "Help");
    click(w, "Done");
    click(w, "Try a sample");
    click(w, "Auto tone");
    view.read_with(w, |s, _| assert_ne!(s.slot().edit.tone, [0; 9]));
    click(w, "reset-Saturation");
    view.read_with(w, |s, _| assert_eq!(s.slot().edit.tone[5], 0));
    click(w, "Resize");
    w.simulate_keystrokes("6 0 0 enter");
    w.run_until_parked();
    view.read_with(w, |s, _| assert_eq!(s.state().board.size, (600, 400)));
    w.simulate_keystrokes("v");
    w.run_until_parked();
    view.read_with(w, |s, _| assert!(s.focus_mode));
    w.simulate_keystrokes("escape");
    w.run_until_parked();
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("new.png");
    sample().source.unwrap().full.save(&file).unwrap();
    click(w, "Open…");
    w.simulate_path_prompt_response(|_| Some(vec![file]));
    w.run_until_parked();
    view.read_with(w, |s, _| {
        assert_eq!(s.docs.len(), 2);
        assert_eq!(s.docs[0].state.board.size, (600, 400));
        assert_eq!(s.state().board.size, (8, 6));
    });
}

#[test]
#[ignore = "requires a GPU or software renderer"]
fn capture_editor() -> gpui::Result<()> {
    let text = gpui_platform::current_platform(true).text_system();
    let mut cx = gpui::HeadlessAppContext::with_platform(
        text,
        Arc::new(gwa_ui::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| gwa_ui::load_fonts(cx))?;
    let window = cx.open_window(size(px(1220.), px(820.)), |window, cx| {
        cx.new(|cx| Editor::new(window, cx))
    })?;
    for name in ["welcome", "adjust", "effects", "export"] {
        window.update(&mut cx, |s, _, cx| {
            match name {
                "adjust" => s.sample(cx),
                "effects" => s.panel = Panel::Effects,
                "export" => s.export_menu = true,
                _ => {}
            }
            cx.notify();
        })?;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
        cx.capture_screenshot(window.into())?
            .save(std::env::temp_dir().join(format!("alchemy-{name}.png")))?;
    }
    Ok(())
}

#[test]
fn fit_photo_preserves_corners_and_respects_rotation() {
    let mut b = Board::default();
    b.insert(0, vec![sample()]);
    b.size = (8, 8);
    b.slots[0].edit.contain = true;
    let out = raster::compose(&b, raster::Quality::Export, false);
    let src = &b.slots[0].source.as_ref().unwrap().full;
    assert_eq!(out[(0, 0)][3], 0);
    assert_eq!(out[(7, 6)], src[(7, 5)]);
    b.slots[0].edit.turns = 1;
    let rotated = raster::compose(&b, raster::Quality::Export, false);
    assert_eq!(rotated, image::imageops::rotate90(&out));
}

#[gpui::test]
fn collage_import_and_reordering(cx: &mut TestAppContext) {
    let (view, w) = cx.add_window_view(Editor::new);
    w.simulate_resize(size(px(1240.), px(880.)));
    w.run_until_parked();
    click(w, "start-Columns");
    click(w, "Add photos…");
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("first.png");
    sample().source.unwrap().full.save(&path).unwrap();
    w.simulate_path_prompt_response(|_| Some(vec![path]));
    w.run_until_parked();
    click(w, "Move →");
    view.read_with(w, |s, _| {
        assert_eq!(s.state().selected, 1);
        assert_eq!(s.slot().name, "first.png");
        assert!(s.state().board.slots[0].source.is_none());
    });
    click(w, "Undo");
    view.read_with(w, |s, _| assert_eq!(s.state().selected, 0));
    click(w, "Fit photo");
    view.read_with(w, |s, _| assert!(s.slot().edit.contain));
}
