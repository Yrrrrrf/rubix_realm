use super::*;
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use std::sync::Arc;

fn click(w: &mut VisualTestContext, selector: &'static str) {
    let rect = w
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("Missing {selector}"));
    w.simulate_click(rect.center(), Modifiers::default());
    w.run_until_parked();
}

#[gpui::test]
fn run_compare_reuse(cx: &mut TestAppContext) {
    let (view, w) = cx.add_window_view(Console::new);
    w.simulate_resize(size(px(1190.), px(880.)));
    w.run_until_parked();
    click(w, "octet-3");
    view.read_with(w, |s, _| assert_eq!(s.byte, 3));
    click(w, "Run test");
    view.read_with(w, |s, _| {
        assert!(!s.live);
        assert!(s.active.is_none());
        assert_eq!(s.history.len(), 1);
        assert!(s.history[0].ok);
        assert!(s.last_trace);
        assert_eq!(s.monitor.latest.as_ref().unwrap().progress, Some(1.));
    });
    click(w, "Inspect bytes");
    click(w, "Last trace");
    click(w, "Clear");
    click(w, "Reuse");
    view.read_with(w, |s, cx| {
        assert_eq!(s.draft.read(cx).text(), "Hello from Sonar!")
    });
    click(w, "Compare modems");
    view.read_with(w, |s, _| {
        assert_eq!(s.history.len(), 3);
        assert!(s.history[0].details.contains("DBPSK"));
        assert!(s.history[1].details.contains("FSK"));
    });
    click(w, "Clear log");
    view.read_with(w, |s, _| assert!(s.history.is_empty()));
}

#[gpui::test]
fn loop_applies_edits_on_the_next_pass(cx: &mut TestAppContext) {
    let (view, w) = cx.add_window_view(Console::new);
    view.update_in(w, |s, window, cx| {
        cx.observe_self(|s, _| {
            // Once the second pass has started, let it finish without repeating.
            if !s.history.is_empty() {
                s.looping = false;
            }
        })
        .detach();
        s.set_text("one".into(), window, cx);
        s.looping = true;
        s.start(Job::Test, cx);
        s.set_text("two".into(), window, cx);
        s.noise = 0;
    });
    w.run_until_parked();
    view.read_with(w, |s, _| {
        assert!(s.active.is_none());
        assert_eq!(s.history.len(), 2);
        assert_eq!(s.history[1].text, "one");
        assert!(s.history[1].details.ends_with("0.30"));
        assert_eq!(s.history[0].text, "two");
        assert!(s.history[0].details.ends_with("0.00"));
        let columns = (s.monitor.latest.as_ref().unwrap().elapsed * realtime::FPS as f32).ceil();
        assert!(s.monitor.history.len() > columns as usize);
    });
}

#[gpui::test]
fn settings_and_mode_are_passive(cx: &mut TestAppContext) {
    let (view, w) = cx.add_window_view(Console::new);
    w.simulate_resize(size(px(1160.), px(810.)));
    w.run_until_parked();
    click(w, "DBPSK");
    click(w, "CRC-32");
    click(w, "Hamming");
    view.read_with(w, |s, _| {
        assert_eq!(s.settings.summary(), "DBPSK  ·  CRC-32  ·  Hamming (7,4)")
    });
    click(w, "CLI defaults");
    click(w, "Live audio");
    view.read_with(w, |s, _| {
        assert_eq!(s.settings, Settings::default());
        assert!(s.live && s.active.is_none());
    });
    assert!(w.debug_bounds("Start listening").is_some());
    click(w, "Simulate");
    w.simulate_resize(size(px(490.), px(760.)));
    w.run_until_parked();
    assert!(w.debug_bounds("Run test").unwrap().right() < px(490.));
}

#[gpui::test]
fn listening_state_and_cancellation(cx: &mut TestAppContext) {
    let (view, w) = cx.add_window_view(Console::new);
    let stop = Stop::default();
    view.update(w, |s, cx| {
        s.set_mode(true);
        s.active = Some(Active {
            job: Job::Listen,
            stop: stop.clone(),
        });
        s.event(Event::Received("test".into()));
        s.event(Event::Scope(realtime::Snapshot {
            samples: vec![0.2; 480],
            peak: 0.2,
            locked: true,
            rejected: 1,
            ..Default::default()
        }));
        cx.notify();
    });
    w.run_until_parked();
    click(w, "Send & resume");
    assert!(stop.cancelled());
    view.read_with(w, |s, _| {
        assert!(s.follow_up == Some(Job::Send));
        assert!(!s.editable());
    });
    w.simulate_keystrokes("escape");
    w.run_until_parked();
    assert!(stop.cancelled());
    view.update(w, |s, _| {
        assert!(s.follow_up.is_none());
        s.event(Event::Received("late".into()));
        assert_eq!(s.history.len(), 1);
    });
}

#[test]
#[ignore = "requires a GPU or software renderer"]
fn capture_sonar() -> gpui::Result<()> {
    let text = gpui_platform::current_platform(true).text_system();
    let mut cx = gpui::HeadlessAppContext::with_platform(
        text,
        Arc::new(gwa_ui::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| gwa_ui::load_fonts(cx))?;
    let window = cx.open_window(size(px(1170.), px(820.)), |w, cx| {
        cx.new(|cx| Console::new(w, cx))
    })?;
    for mode in ["test", "trace", "live"] {
        window.update(&mut cx, |s, _, cx| {
            s.set_mode(mode == "live");
            match mode {
                "test" => s.start(Job::Compare, cx),
                "trace" => s.start(Job::Test, cx),
                _ => {}
            }
            cx.notify();
        })?;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, w, cx| w.draw(cx).clear(cx))?;
        let path = format!("sonar-{mode}.png");
        cx.capture_screenshot(window.into())?
            .save(std::env::temp_dir().join(path))?;
    }
    Ok(())
}

// Run only with a private PulseAudio null sink named SonarLab. Never use a
// default device here, even when the virtual sink cannot be found.
#[test]
#[ignore = "requires a private SonarLab virtual sound device"]
fn virtual_audio_round_trip() {
    let input = audio::scan(true)
        .unwrap()
        .into_iter()
        .find(|d| d.name == "Monitor of SonarLab")
        .expect("SonarLab monitor");
    let output = audio::scan(false)
        .unwrap()
        .into_iter()
        .find(|d| d.name == "SonarLab")
        .expect("SonarLab sink");
    use std::time::{Duration, Instant};
    let stop = Stop::default();
    let (events, rx) = async_channel::bounded(256);
    let config = Settings::default();
    let capture = std::thread::spawn({
        let stop = stop.clone();
        let tx = events.clone();
        move || audio::listen(config, Some(&input.id), &stop, &tx)
    });
    let end = Instant::now() + Duration::from_secs(8);
    let mut received = None;
    let mut sent = false;
    let mut locked = false;
    let mut played = false;
    while Instant::now() < end {
        match rx.try_recv() {
            Ok(Event::Scope(_)) if !sent => {
                sent = true;
                audio::play(config, "sonar test", Some(&output.id), 0.2, &stop, &events).unwrap();
            }
            Ok(Event::Scope(frame)) => {
                locked |= frame.progress.is_none() && frame.locked;
                played |= frame.progress == Some(1.);
            }
            Ok(Event::Received(text)) => received = Some(text),
            _ => std::thread::sleep(Duration::from_millis(10)),
        }
        if received.is_some() && locked && played {
            break;
        }
    }
    stop.cancel();
    capture.join().unwrap().unwrap();
    assert!(locked && played);
    assert_eq!(received.as_deref(), Some("sonar test"));
}
