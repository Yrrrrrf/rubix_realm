mod audio;
mod protocol;
mod realtime;
mod ui;

use audio::{Device, Event, Stop};
use gpui::{Context, Entity, FocusHandle, Window, prelude::*};
use gwa_core::zoom::Zoom;
use gwa_ui::{AppConfig, LineInput, Zoomable};
use protocol::{Modulation, Settings};
use realtime::Monitor;
use sonar::dtp::datalink::MAX_PAYLOAD;
use std::collections::VecDeque;

pub fn launch() {
    gwa_ui::launch(
        AppConfig {
            title: "Sonar",
            app_id: "dev.yrrrrrf.gwa.sonar",
            width: 1170.,
            height: 820.,
        },
        gwa_ui::bind_keys,
        Console::new,
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    Test,
    Compare,
    Send,
    Listen,
}
struct Active {
    job: Job,
    stop: Stop,
}
impl Drop for Active {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

struct Record {
    title: &'static str,
    text: String,
    details: String,
    ok: bool,
}

struct Console {
    zoom: Zoom,
    focus: FocusHandle,
    draft: Entity<LineInput>,
    live: bool,
    settings: Settings,
    noise: u8,
    volume: u8,
    byte: usize,
    active: Option<Active>,
    monitor: Monitor,
    looping: bool,
    follow_up: Option<Job>,
    last_trace: bool,
    history: VecDeque<Record>,
    status: String,
    error: bool,
    scanning: bool,
    inputs: Vec<Device>,
    outputs: Vec<Device>,
    input: Option<String>,
    output: Option<String>,
}
impl Zoomable for Console {
    fn zoom_mut(&mut self) -> &mut Zoom {
        &mut self.zoom
    }
}
impl Console {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let draft = cx.new(|cx| {
            LineInput::new(
                "message",
                "SonarMessage",
                "Enter a short message",
                "Hello from Sonar!".into(),
                cx,
            )
            .dark()
        });
        draft.read(cx).focus_handle().focus(window, cx);
        cx.observe(&draft, |s, _, cx| {
            s.byte = 0;
            if s.active.is_none() {
                s.last_trace = false;
            }
            cx.notify();
        })
        .detach();
        Self {
            zoom: Zoom::default(),
            focus: cx.focus_handle(),
            draft,
            live: false,
            settings: Settings::default(),
            noise: 30,
            volume: 20,
            byte: 0,
            active: None,
            monitor: Monitor::default(),
            looping: false,
            follow_up: None,
            last_trace: false,
            history: VecDeque::new(),
            status: "Ready to simulate. No audio devices are in use.".into(),
            error: false,
            scanning: false,
            inputs: vec![],
            outputs: vec![],
            input: None,
            output: None,
        }
    }
    fn set_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.draft.update(cx, |d, cx| {
            d.set_text(text, window, cx);
            d.focus_handle().focus(window, cx);
        });
    }
    fn record(&mut self, title: &'static str, text: String, details: String, ok: bool) {
        self.history.push_front(Record {
            title,
            text,
            details,
            ok,
        });
        self.history.truncate(100);
    }
    fn set_mode(&mut self, live: bool) {
        if self.active.is_some() || self.live == live {
            return;
        }
        self.live = live;
        self.last_trace = false;
        self.monitor = Monitor::default();
        self.error = false;
        self.status = if live {
            "Microphone off. Start listening or send one message."
        } else {
            "Silent test. No microphone or speaker needed."
        }
        .into();
    }
    fn scan(&mut self, cx: &mut Context<Self>) {
        if self.scanning || self.active.is_some() {
            return;
        }
        self.scanning = true;
        let task = cx.background_spawn(async { (audio::scan(true), audio::scan(false)) });
        cx.spawn(async move |this, cx| {
            let (inputs, outputs) = task.await;
            _ = this.update(cx, |s, cx| {
                s.scanning = false;
                let err = inputs
                    .as_ref()
                    .err()
                    .or(outputs.as_ref().err())
                    .map(ToString::to_string);
                s.inputs = inputs.unwrap_or_default();
                s.outputs = outputs.unwrap_or_default();
                if s.live {
                    s.error = err.is_some();
                    s.status = err.unwrap_or_else(|| {
                        format!(
                            "Found {} inputs and {} outputs. Select a device below.",
                            s.inputs.len(),
                            s.outputs.len()
                        )
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn running(&self, job: Job) -> bool {
        self.active.as_ref().is_some_and(|a| a.job == job)
    }
    fn editable(&self) -> bool {
        self.active.is_none()
            || self.looping
            || (self.running(Job::Listen) && self.follow_up.is_none())
    }
    fn reply(&mut self, cx: &Context<Self>) {
        let len = self.draft.read(cx).text().len();
        if !self.running(Job::Listen)
            || self.follow_up.is_some()
            || !(1..=MAX_PAYLOAD).contains(&len)
        {
            return;
        }
        if let Some(active) = &self.active
            && !active.stop.cancelled()
        {
            self.follow_up = Some(Job::Send);
            active.stop.cancel();
            self.status = "Pausing microphone to send reply…".into();
        }
    }
    fn stop(&mut self) {
        self.looping = false;
        self.follow_up = None;
        if let Some(active) = &self.active {
            active.stop.cancel();
            self.status = "Stopping…".into();
        }
    }
    fn start(&mut self, job: Job, cx: &mut Context<Self>) {
        if self.active.is_some()
            || self.scanning
            || self.live != matches!(job, Job::Send | Job::Listen)
        {
            return;
        }
        let text = self.draft.read(cx).text().to_owned();
        if job != Job::Listen && (text.is_empty() || text.len() > MAX_PAYLOAD) {
            self.looping = false;
            self.follow_up = None;
            self.error = true;
            self.status = "Enter a message between 1 and 255 bytes.".into();
            return;
        }
        self.error = false;
        self.last_trace = false;
        if !self.looping {
            self.monitor = Monitor::default();
        }
        self.status = match job {
            Job::Test if self.looping => {
                "Looping silently. Text and noise changes apply on the next pass."
            }
            Job::Test => "Streaming a silent round trip at 300 baud…",
            Job::Compare => "Testing both modems in the same simulated room…",
            Job::Listen => "Opening microphone…",
            Job::Send => "Opening speaker…",
        }
        .into();
        let stop = Stop::default();
        self.active = Some(Active {
            job,
            stop: stop.clone(),
        });
        let settings = self.settings;
        let noise = self.noise as f32 / 100.;
        let volume = self.volume as f32 / 100.;
        let input = self.input.clone();
        let output = self.output.clone();
        let (tx, rx) = async_channel::bounded(realtime::COLUMNS + 1);
        let payload = text.clone();
        let worker = cx.background_spawn(async move {
            let mut results = Vec::new();
            match job {
                Job::Test => {
                    results.push((
                        settings,
                        realtime::simulate(settings, &payload, noise, &stop, &tx)?,
                    ));
                }
                Job::Compare => {
                    for modulation in [Modulation::Fsk, Modulation::Dbpsk] {
                        if stop.cancelled() {
                            break;
                        }
                        let profile = Settings {
                            modulation,
                            ..settings
                        };
                        results.push((profile, profile.simulate(&payload, noise)?));
                    }
                }
                Job::Listen => audio::listen(settings, input.as_deref(), &stop, &tx)?,
                Job::Send => {
                    audio::play(settings, &payload, output.as_deref(), volume, &stop, &tx)?
                }
            }
            Ok::<_, sonar::Error>(results)
        });
        cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if this
                    .update(cx, |s, cx| {
                        s.event(event);
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            let outcome = worker.await;
            _ = this.update(cx, |s, cx| {
                let failed = outcome.is_err();
                s.finish(job, settings, text, noise, outcome);
                if failed {
                    s.follow_up = None;
                    s.looping = false;
                }
                if let Some(next) = s.follow_up.take() {
                    if next == Job::Send {
                        s.follow_up = Some(Job::Listen);
                    }
                    s.start(next, cx);
                } else if s.looping {
                    s.start(Job::Test, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn finish(
        &mut self,
        job: Job,
        settings: Settings,
        text: String,
        noise: f32,
        outcome: sonar::Result<Vec<(Settings, bool)>>,
    ) {
        let cancelled = self.active.take().is_some_and(|a| a.stop.cancelled());
        if job == Job::Listen {
            self.monitor = Monitor::default();
        }
        self.last_trace = self.monitor.latest.is_some();
        if cancelled {
            self.status = match job {
                Job::Listen => "Listening stopped. Microphone off.",
                Job::Send => "Playback stopped. The message may be incomplete.",
                _ => "Simulation stopped.",
            }
            .into();
            return;
        }
        match outcome {
            Ok(_) if job == Job::Send => {
                self.record("Played", text, settings.summary(), true);
                self.status = "Playback finished. Sonar does not confirm delivery.".into();
            }
            Ok(_) if job == Job::Listen => {
                self.status = "Listening stopped. Microphone off.".into();
            }
            Ok(results) => {
                let count = results.iter().filter(|(_, ok)| *ok).count();
                self.error = count < results.len();
                self.status = if self.error {
                    format!(
                        "{count} of {} decoded exactly. Reduce noise or try correction.",
                        results.len()
                    )
                } else {
                    "Round trip successful. Received bytes match the message.".into()
                };
                for (profile, ok) in results {
                    self.record(
                        if ok { "Matched" } else { "Missed" },
                        text.clone(),
                        format!("{}  ·  Noise {noise:.2}", profile.summary()),
                        ok,
                    );
                }
            }
            Err(e) => {
                self.error = true;
                self.status = format!("Could not complete the operation. {e}");
            }
        }
    }
    fn event(&mut self, event: Event) {
        if self.active.as_ref().is_none_or(|a| a.stop.cancelled()) {
            return;
        }
        match event {
            Event::Opened(name, rate) => {
                self.status = format!(
                    "{}  ·  {name}  ·  {rate} Hz",
                    if self.running(Job::Listen) {
                        "Microphone on"
                    } else if self.follow_up == Some(Job::Listen) {
                        "Playing reply, then listening again"
                    } else {
                        "Playing"
                    }
                );
            }
            Event::Scope(snapshot) => self.monitor.push(snapshot),
            Event::Received(text) => self.record("Received", text, self.settings.summary(), true),
        }
    }
}

#[cfg(test)]
mod tests;
