use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use gwa_canvas3d::Canvas3DHost;
use gwa_lab::{Experiment, LabApp, bind_keys};

fn app(cx: &mut TestAppContext) -> (Entity<LabApp>, &mut VisualTestContext) {
    cx.update(bind_keys);
    let (view, window) = cx.add_window_view(LabApp::new);
    window.simulate_resize(size(px(1240.), px(820.)));
    // Pause immediately so tests drive simulation steps deterministically.
    view.update(window, |app, cx| app.toggle_pause(cx));
    window.run_until_parked();
    (view, window)
}

#[gpui::test]
fn every_experiment_renders_and_steps_cleanly(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    for exp in Experiment::ALL {
        view.update(window, |app, cx| {
            app.select_experiment(exp, cx);
            app.step_sim(0.25);
        });
        window.run_until_parked();
        assert_eq!(view.read_with(window, |app, _| app.active), exp);
    }
}

#[gpui::test]
fn clicking_wave_surface_drops_a_ripple(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    view.update(window, |app, cx| {
        app.select_experiment(Experiment::Waves, cx);
    });
    window.run_until_parked();

    let center = window.debug_bounds("canvas-3d").unwrap().center();
    window.simulate_click(center, Modifiers::default());
    window.run_until_parked();

    assert_eq!(view.read_with(window, |app, _| app.waves.ripple_count()), 1);
}

#[gpui::test]
fn platonic_solids_selection_and_explode_work(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    view.update(window, |app, cx| {
        app.select_experiment(Experiment::Solids, cx);
    });
    window.run_until_parked();

    let bounds = window.debug_bounds("canvas-3d").unwrap();
    let tetra_screen = view.read_with(window, |app, _| {
        let obj = &app.solids.objects()[0];
        app.viewport
            .camera
            .project(obj.center, bounds)
            .expect("tetrahedron visible")
            .0
    });
    window.simulate_click(tetra_screen, Modifiers::default());
    window.run_until_parked();

    let label = view
        .read_with(window, |app, _| app.hud_selection_label())
        .expect("selected solid HUD");
    assert!(label.contains("V-E+F=2"), "unexpected HUD: {label}");

    window.simulate_keystrokes("x");
    window.run_until_parked();
    assert!(view.read_with(window, |app, _| app.solids.exploded));
}

#[gpui::test]
fn lorenz_chaos_diverges_and_space_toggles_pause(cx: &mut TestAppContext) {
    let (view, window) = app(cx);
    view.update(window, |app, cx| {
        app.select_experiment(Experiment::Chaos, cx);
        for _ in 0..40 {
            app.step_sim(0.05);
        }
    });
    window.run_until_parked();

    let divergence = view.read_with(window, |app, _| app.chaos.divergence());
    assert!(divergence.is_finite() && divergence > 0.0);

    assert!(view.read_with(window, |app, _| app.paused));
    window.simulate_keystrokes("space");
    window.run_until_parked();
    assert!(!view.read_with(window, |app, _| app.paused));
}
