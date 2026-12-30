//! Offscreen captures of every experiment, for visual review.
//! Run with `cargo test -p gwa-lab --test render -- --ignored`; PNGs land in the temp dir.

use std::sync::Arc;

use gpui::{HeadlessAppContext, prelude::*, px, size};
use gwa_lab::{Experiment, LabApp};

#[test]
#[ignore = "requires a GPU or software renderer"]
fn capture_every_experiment() -> gpui::Result<()> {
    let text = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text,
        Arc::new(gwa_ui::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| gwa_ui::load_fonts(cx))?;
    let (w, h) = std::env::var("LAB_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1280., 820.));
    let window = cx.open_window(size(px(w), px(h)), |window, cx| {
        cx.new(|cx| LabApp::new(window, cx))
    })?;
    for exp in Experiment::ALL {
        window.update(&mut cx, |app, _, cx| {
            app.select_experiment(exp, cx);
            if app.paused {
                app.toggle_pause(cx);
            }
            for _ in 0..90 {
                app.step_sim(1.0 / 60.0);
            }
            app.toggle_pause(cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
        let frame = cx.capture_screenshot(window.into())?;
        frame.save(std::env::temp_dir().join(format!("gwa-lab-{}.png", exp.id())))?;
    }
    Ok(())
}

/// Fly mode after a short walk, under each lens filter.
#[test]
#[ignore = "requires a GPU or software renderer"]
fn capture_fly_mode_through_every_lens() -> gpui::Result<()> {
    use gwa_canvas3d::{LensFilter, Move};

    let text = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text,
        Arc::new(gwa_ui::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| gwa_ui::load_fonts(cx))?;
    let window = cx.open_window(size(px(1280.), px(820.)), |window, cx| {
        cx.new(|cx| LabApp::new(window, cx))
    })?;
    window.update(&mut cx, |app, _, cx| {
        app.select_experiment(Experiment::Solids, cx);
        app.step_sim(1.0);
        app.toggle_pause(cx);
        let vp = &mut app.viewport;
        vp.toggle_nav_mode();
        for (mv, secs) in [
            (Move::Forward, 1.4),
            (Move::TurnRight, 0.25),
            (Move::Up, 0.3),
        ] {
            vp.held.press(mv);
            vp.step_keys(secs);
            vp.held.clear();
        }
    })?;
    for lens in LensFilter::ALL {
        window.update(&mut cx, |app, _, cx| {
            app.viewport.camera.lens = lens;
            cx.notify();
        })?;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
        let frame = cx.capture_screenshot(window.into())?;
        frame.save(std::env::temp_dir().join(format!("gwa-lab-fly-{}.png", lens.label())))?;
    }
    Ok(())
}

/// The pointer probe: mouse resting on a solid, and on the wave surface.
#[test]
#[ignore = "requires a GPU or software renderer"]
fn capture_pointer_probe() -> gpui::Result<()> {
    use gwa_canvas3d::Vec3;

    let text = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text,
        Arc::new(gwa_ui::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| gwa_ui::load_fonts(cx))?;
    let window = cx.open_window(size(px(1280.), px(820.)), |window, cx| {
        cx.new(|cx| LabApp::new(window, cx))
    })?;
    for (exp, offset) in [
        (Experiment::Solids, Vec3::new(0.0, 0.3, 0.0)),
        (Experiment::Waves, Vec3::new(1.5, 1.0, 2.0)),
    ] {
        window.update(&mut cx, |app, _, cx| {
            app.select_experiment(exp, cx);
            app.step_sim(1.0);
            if !app.paused {
                app.toggle_pause(cx);
            }
        })?;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
        window.update(&mut cx, |app, _, cx| {
            let bounds = app.viewport.bounds().expect("painted once");
            let center = match exp {
                Experiment::Solids => app.solids.objects()[1].center,
                _ => Vec3::ZERO,
            };
            let (at, _) = app
                .viewport
                .camera
                .project(center + offset, bounds)
                .unwrap();
            app.viewport.hover_position = Some(at);
            cx.notify();
        })?;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
        let frame = cx.capture_screenshot(window.into())?;
        frame.save(std::env::temp_dir().join(format!("gwa-lab-probe-{}.png", exp.id())))?;
    }
    Ok(())
}
