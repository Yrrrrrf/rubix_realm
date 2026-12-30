//! Sample-clocked display data. All analysis happens off the UI and audio callbacks.
use crate::{
    audio::{Event, Stop},
    protocol::Settings,
};
use async_channel::Sender;
use sonar::{dtp::PhysicalLayer, prelude::*};
use std::{
    collections::VecDeque,
    f32::consts::TAU,
    thread,
    time::{Duration, Instant},
};

pub const BANDS: usize = 24;
pub const COLUMNS: usize = 75;
pub const FPS: usize = 30;
pub const STEP_HZ: usize = 150;
pub type Spectrum = [f32; BANDS];

#[derive(Default)]
pub struct Monitor {
    pub latest: Option<Snapshot>,
    pub history: VecDeque<Spectrum>,
}
impl Monitor {
    pub fn push(&mut self, snapshot: Snapshot) {
        if self.history.len() == COLUMNS {
            self.history.pop_front();
        }
        self.history.push_back(snapshot.bands);
        self.latest = Some(snapshot);
    }
}

#[derive(Default)]
pub struct Snapshot {
    pub samples: Vec<f32>,
    pub peak: f32,
    pub bands: Spectrum,
    pub locked: bool,
    pub rejected: usize,
    pub bytes: usize,
    pub elapsed: f32,
    pub progress: Option<f32>,
}

pub struct Analyzer {
    rate: usize,
    window: Vec<f32>,
    coefficients: Spectrum,
    block: Vec<f32>,
    consumed: usize,
    total: Option<usize>,
    pub locked: bool,
    pub rejected: usize,
    pub bytes: usize,
}

impl Analyzer {
    pub fn new(rate: u32, total: Option<usize>) -> Self {
        let rate = rate as usize;
        let n = (rate / 100).max(2);
        let window = (0..n)
            .map(|i| 0.5 - 0.5 * (TAU * i as f32 / n as f32).cos())
            .collect();
        let coefficients =
            std::array::from_fn(|i| 2. * (TAU * ((i + 1) * STEP_HZ) as f32 / rate as f32).cos());
        Self {
            rate,
            window,
            coefficients,
            block: Vec::with_capacity(rate / FPS + 1),
            consumed: 0,
            total,
            locked: false,
            rejected: 0,
            bytes: 0,
        }
    }
    // Each column holds the strongest Hann-windowed response per band across
    // the block, so short changes of tone are still visible between UI frames.
    fn spectrum(&self) -> Spectrum {
        let n = self.window.len();
        let mut bands = [0f32; BANDS];
        for segment in self.block.chunks_exact(n) {
            for (i, level) in bands.iter_mut().enumerate() {
                if (i + 1) * STEP_HZ >= self.rate / 2 {
                    break;
                }
                let coeff = self.coefficients[i];
                let mut a = 0.;
                let mut b = 0.;
                for (&sample, &weight) in segment.iter().zip(&self.window) {
                    (a, b) = (sample * weight + coeff * a - b, a);
                }
                let amplitude = (a * a + b * b - coeff * a * b).max(0.).sqrt() * 4. / n as f32;
                *level = level.max(amplitude);
            }
        }
        bands
    }
    pub fn feed(&mut self, mut samples: &[f32], events: &Sender<Event>) {
        while !samples.is_empty() {
            let take = samples
                .len()
                .min((self.rate / FPS).max(1) - self.block.len());
            self.block.extend_from_slice(&samples[..take]);
            samples = &samples[take..];
            self.consumed += take;
            if self.block.len() < self.rate / FPS && self.total != Some(self.consumed) {
                continue;
            }
            // Keep a slot available for the last finite playback update even
            // when rendering falls behind. Capture has no fixed end.
            let final_frame = self.total == Some(self.consumed);
            let reserve = usize::from(self.total.is_some() && !final_frame);
            if events
                .capacity()
                .is_none_or(|cap| events.len() + reserve < cap)
            {
                let start = self.block.len().saturating_sub(self.window.len());
                let snapshot = Snapshot {
                    samples: self.block[start..].to_vec(),
                    peak: self.block.iter().fold(0_f32, |p, s| p.max(s.abs())),
                    bands: self.spectrum(),
                    locked: self.locked,
                    rejected: self.rejected,
                    bytes: self.bytes,
                    elapsed: self.consumed as f32 / self.rate as f32,
                    progress: self.total.map(|n| self.consumed as f32 / n as f32),
                };
                // Never hold up the receiver to paint a stale frame.
                let _ = events.try_send(Event::Scope(snapshot));
            }
            self.block.clear();
        }
    }
}

/// Stream the same half-amplitude signal and seeded white noise as Sonar's
/// Simulated medium. Its one second of pre-roll and half second of tail are
/// decoded without waiting so only on-air time is paced.
pub fn simulate(
    settings: Settings,
    text: &str,
    noise: f32,
    stop: &Stop,
    events: &Sender<Event>,
) -> Result<bool> {
    let rate = Signal::default().sample_rate;
    let packet = settings.packet(text)?;
    let tx = settings.phy(rate).transmit(&packet.frame);
    let mut rx = settings.phy(rate);
    let mut frames = settings.framer();
    let mut meter = Analyzer::new(rate, Some(tx.len()));
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut messages = Vec::new();
    let second = rate as usize;
    let mut block = vec![0.; second / 100];
    let mut started = Instant::now();
    for from in (0..second + tx.len() + second / 2).step_by(block.len()) {
        if stop.cancelled() || events.is_closed() {
            return Ok(false);
        }
        if from == second {
            started = Instant::now();
        }
        for (i, sample) in block.iter_mut().enumerate() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let random = (seed >> 40) as f32 / (1u64 << 23) as f32 - 1.;
            let signal = tx
                .get((from + i).wrapping_sub(second))
                .copied()
                .unwrap_or(0.);
            *sample = signal * 0.5 + noise * random;
        }
        let bytes = rx.receive(&block);
        messages.extend(frames.extend(&bytes));
        if from >= second && from < second + tx.len() {
            let offset = from - second;
            let count = block.len().min(tx.len() - offset);
            let deadline = Duration::from_secs_f64((offset + count) as f64 / rate as f64);
            thread::sleep(deadline.saturating_sub(started.elapsed()));
            meter.bytes += bytes.len();
            meter.locked = rx.is_receiving();
            meter.rejected = frames.rejected();
            meter.feed(&block[..count], events);
        }
    }
    Ok(messages.len() == 1 && messages[0].as_ref() == text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traces_track_both_carriers_across_buffer_boundaries() {
        for (rate, hz) in [(48_000, 1200), (44_100, 2400)] {
            let (tx, rx) = async_channel::bounded(128);
            let mut analyzer = Analyzer::new(rate, None);
            let mut monitor = Monitor::default();
            let tone: Vec<_> = (0..rate * 3)
                .map(|i| 0.5 * (TAU * hz as f32 * i as f32 / rate as f32).sin())
                .collect();
            for chunk in tone.chunks(513) {
                analyzer.feed(chunk, &tx);
            }
            assert_eq!(rx.len(), 3 * FPS);
            while let Ok(Event::Scope(frame)) = rx.try_recv() {
                let band = hz / STEP_HZ - 1;
                assert!((frame.bands[band] - 0.5).abs() < 0.01);
                assert!(frame.bands.iter().all(|level| *level <= frame.bands[band]));
                monitor.push(frame);
            }
            assert_eq!(monitor.history.len(), COLUMNS);
            assert_eq!(monitor.latest.unwrap().elapsed, 3.);
        }
    }

    #[test]
    fn timed_round_trip_tracks_lock_and_completion() {
        let settings = Settings::default();
        let seconds = settings.packet("hi").unwrap().seconds;
        let (tx, rx) = async_channel::bounded(64);
        let stop = Stop::default();
        let start = Instant::now();
        let matched = simulate(settings, "hi", 0.3, &stop, &tx).unwrap();
        assert!(start.elapsed().as_secs_f32() >= seconds - 0.01);
        assert!(matched && settings.simulate("hi", 0.3).unwrap());
        let mut locked = false;
        let mut last = Snapshot::default();
        while let Ok(Event::Scope(frame)) = rx.try_recv() {
            assert!(frame.elapsed > last.elapsed);
            locked |= frame.locked;
            last = frame;
        }
        assert!(locked && last.bytes > 0);
        assert_eq!(last.progress, Some(1.));
        stop.cancel();
        assert!(!simulate(settings, "hi", 0.3, &stop, &tx).unwrap());
        assert!(rx.is_empty());
    }
}
