//! Hardware runs on a worker. Only short scope snapshots and decoded text reach GPUI.
use crate::{
    protocol::Settings,
    realtime::{Analyzer, Snapshot},
};
use async_channel::Sender;
use cpal::traits::{DeviceTrait, StreamTrait};
use sonar::{
    audio::{self, capture::AudioCapture},
    dtp::PhysicalLayer,
    prelude::*,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub rate: u32,
}
pub fn scan(input: bool) -> Result<Vec<Device>> {
    let devices = audio::devices(input)?;
    Ok(devices
        .iter()
        .filter_map(|d| {
            Some(Device {
                id: d.id().ok()?.to_string(),
                name: audio::device_name(d),
                rate: audio::stream_config(d, input, Some(48000))
                    .ok()?
                    .sample_rate,
            })
        })
        .collect())
}

fn select(input: bool, id: Option<&str>) -> Result<(cpal::Device, cpal::StreamConfig)> {
    let device = match id {
        None => audio::find_device(input, None)?,
        Some(id) => audio::devices(input)?
            .into_iter()
            .find(|d| d.id().is_ok_and(|v| v.to_string() == id))
            .ok_or("Device disconnected. Refresh devices and select another.")?,
    };
    let config = audio::stream_config(&device, input, Some(48000))?;
    Ok((device, config))
}

pub enum Event {
    Opened(String, u32),
    Scope(Snapshot),
    Received(String),
}

#[derive(Default, Clone)]
pub struct Stop(Arc<AtomicBool>);
impl Stop {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

pub fn listen(
    settings: Settings,
    id: Option<&str>,
    stop: &Stop,
    events: &Sender<Event>,
) -> Result<()> {
    let (device, config) = select(true, id)?;
    if stop.cancelled() {
        return Ok(());
    }
    let rate = config.sample_rate;
    let capture = AudioCapture::with_config(device, config);
    let mut phy = settings.phy(rate);
    let mut frames = settings.framer();
    let stream = capture.start_listening()?;
    stream.play()?;
    events.send_blocking(Event::Opened(audio::device_name(&capture.device), rate))?;
    let mut last_input = Instant::now();
    let mut meter = Analyzer::new(rate, None);
    let started = Instant::now();
    let mut settled = false;
    let mut quiet_since = started;
    while !stop.cancelled() && !events.is_closed() {
        thread::sleep(Duration::from_millis(8));
        let samples = capture.get_samples();
        if samples.is_empty() {
            if last_input.elapsed() > Duration::from_secs(4) {
                return Err(
                    "No microphone samples. Check permissions or choose another input.".into(),
                );
            }
            continue;
        }
        last_input = Instant::now();
        if samples.len() > rate as usize * 2 {
            return Err("Decoder fell behind. Try FSK or reduce CPU load.".into());
        }
        if !settled {
            // Some inputs have a DC offset during startup, as in Sound::open_microphone.
            let mean = samples.iter().sum::<f32>() / samples.len() as f32;
            if mean.abs() >= 0.1 {
                quiet_since = Instant::now();
            }
            settled = quiet_since.elapsed() >= Duration::from_millis(300)
                || started.elapsed() >= Duration::from_secs(3);
            if !settled {
                continue;
            }
        }
        for part in samples.chunks((rate / 100).max(1) as usize) {
            if stop.cancelled() {
                return Ok(());
            }
            let bytes = phy.receive(part);
            meter.bytes += bytes.len();
            for message in frames.extend(&bytes) {
                events.send_blocking(Event::Received(
                    String::from_utf8_lossy(&message).into_owned(),
                ))?;
            }
            meter.locked = phy.is_receiving();
            meter.rejected = frames.rejected();
            meter.feed(part, events);
        }
    }
    Ok(())
}

// Sonar's play_to_end blocks until playback completes. Own the CPAL stream here
// so Stop and window close can drop it even during a long frame.
pub fn play(
    settings: Settings,
    text: &str,
    id: Option<&str>,
    volume: f32,
    stop: &Stop,
    events: &Sender<Event>,
) -> Result<()> {
    let packet = settings.packet(text)?;
    let (device, config) = select(false, id)?;
    let mut data = settings.phy(config.sample_rate).transmit(&packet.frame);
    for v in &mut data {
        *v *= volume.clamp(0., 1.);
    }
    let samples = Arc::new(data);
    let output = samples.clone();
    if stop.cancelled() {
        return Ok(());
    }
    let name = audio::device_name(&device);
    let channels = usize::from(config.channels.max(1));
    let rate = config.sample_rate;
    let (tx, rx) = mpsc::sync_channel::<std::result::Result<Duration, String>>(1);
    let errors = tx.clone();
    let mut pos = 0;
    let mut finished = false;
    // Follow device playback timestamps rather than the time spent opening
    // the stream. The callback only publishes the start and submitted cursor.
    let clock = Instant::now();
    let start_us = Arc::new(AtomicU64::new(u64::MAX));
    let start_write = start_us.clone();
    let written = Arc::new(AtomicUsize::new(0));
    let cursor = written.clone();
    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
            if pos == 0 {
                let time = info.timestamp();
                let latency = time.playback.saturating_duration_since(time.callback);
                start_write.store(
                    (clock.elapsed() + latency).as_micros() as u64,
                    Ordering::Release,
                );
            }
            for frame in data.chunks_mut(channels) {
                frame.fill(output.get(pos).copied().unwrap_or_default());
                pos += 1;
            }
            cursor.store(pos.min(output.len()), Ordering::Release);
            if !finished && pos >= output.len() {
                let time = info.timestamp();
                let latency = time.playback.saturating_duration_since(time.callback);
                let buffer =
                    Duration::from_secs_f32(data.len() as f32 / channels as f32 / rate as f32);
                let _ = tx.try_send(Ok(latency + buffer));
                finished = true;
            }
        },
        move |error| {
            if !matches!(
                error.kind(),
                cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied
            ) {
                let _ = errors.try_send(Err(error.to_string()));
            }
        },
        None,
    )?;
    if stop.cancelled() {
        return Ok(());
    }
    stream.play()?;
    events.send_blocking(Event::Opened(name, rate))?;
    let start = Instant::now();
    let mut drain = None;
    let mut meter = Analyzer::new(rate, Some(samples.len()));
    let mut shown = 0;
    while !stop.cancelled() && !events.is_closed() {
        match rx.recv_timeout(Duration::from_millis(12)) {
            Ok(Ok(latency)) => drain = Some(Instant::now() + latency),
            Ok(Err(message)) => return Err(message.into()),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("Output disconnected.".into()),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if drain.is_some_and(|end| Instant::now() >= end) {
            meter.feed(&samples[shown..], events);
            break;
        }
        let secs = start.elapsed().as_secs_f32();
        if secs > packet.seconds + 5. {
            return Err("Output timed out. Check your speaker.".into());
        }
        let played =
            (clock.elapsed().as_micros() as u64).saturating_sub(start_us.load(Ordering::Acquire));
        let end =
            ((played * rate as u64 / 1_000_000) as usize).min(written.load(Ordering::Acquire));
        meter.feed(&samples[shown..end], events);
        shown = end;
    }
    Ok(())
}
