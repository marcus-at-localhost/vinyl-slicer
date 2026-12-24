//! Simple preview playback through the default output device.
//!
//! Besides plain playback it can leave parts out (the faults marked for removal, with
//! the same crossfade the export uses) and loop a range, so a repair can be heard and
//! adjusted while it plays. Positions stay in source time throughout.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

use crate::faults::Removal;

struct Shared {
    samples: Arc<Vec<f32>>,
    channels: usize,
    rate: u32,
    /// Position in source frames.
    pos: f64,
    playing: bool,
    stop_at: Option<f64>,
    /// Parts jumped over while playing (source frames, sorted, not overlapping).
    skips: Vec<Removal>,
    /// Play this range (source frames) again and again.
    looped: Option<(f64, f64)>,
    /// Highest absolute sample sent per channel since the meter last asked.
    peaks: [f32; 2],
}

pub struct Player {
    shared: Arc<Mutex<Shared>>,
    stream: Option<cpal::Stream>,
    pub error: Option<String>,
    /// How often `toggle` was called.
    #[cfg(test)]
    pub toggles: u32,
    /// Counts the starts, stops and jumps: what was started is over when it moved on.
    run: u64,
}

impl Player {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Mutex::new(Shared {
                samples: Arc::new(Vec::new()),
                channels: 2,
                rate: 44_100,
                pos: 0.0,
                playing: false,
                stop_at: None,
                skips: Vec::new(),
                looped: None,
                peaks: [0.0; 2],
            })),
            stream: None,
            error: None,
            run: 0,
            #[cfg(test)]
            toggles: 0,
        }
    }

    pub fn set_audio(&mut self, samples: Arc<Vec<f32>>, channels: usize, rate: u32) {
        let mut s = self.shared.lock().unwrap();
        s.samples = samples;
        s.channels = channels.max(1);
        s.rate = rate;
        s.pos = 0.0;
        s.playing = false;
        s.stop_at = None;
        s.skips.clear();
        s.looped = None;
        s.peaks = [0.0; 2];
    }

    /// The level of what was sent to the output since the last call, per channel (left,
    /// right; 1.0 is full scale), and starts anew.
    pub fn take_peaks(&self) -> [f32; 2] {
        std::mem::take(&mut self.shared.lock().unwrap().peaks)
    }

    /// As if the output had played this level: tests open no sound device.
    #[cfg(test)]
    pub fn put_peaks(&mut self, peaks: [f32; 2]) {
        self.shared.lock().unwrap().peaks = peaks;
    }

    /// The parts the output jumps over: tests hear nothing.
    #[cfg(test)]
    pub fn skips(&self) -> Vec<Removal> {
        self.shared.lock().unwrap().skips.clone()
    }

    fn ensure_stream(&mut self) -> bool {
        // Tests never open a sound device; playing, position and loop still change.
        if cfg!(test) || self.stream.is_some() {
            return true;
        }
        match open_stream(self.shared.clone()) {
            Ok(st) => {
                self.stream = Some(st);
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }

    /// Seconds.
    pub fn position(&self) -> f64 {
        let s = self.shared.lock().unwrap();
        s.pos / s.rate as f64
    }

    pub fn is_playing(&self) -> bool {
        self.shared.lock().unwrap().playing
    }

    /// The number of the playback under way; a jump inside a loop keeps it.
    pub fn run(&self) -> u64 {
        self.run
    }

    pub fn seek(&mut self, t: f64) {
        let mut s = self.shared.lock().unwrap();
        if s.looped.is_none() {
            self.run += 1;
        }
        s.pos = t.max(0.0) * s.rate as f64;
        s.stop_at = None;
    }

    pub fn play_range(&mut self, from: f64, to: Option<f64>) {
        if !self.ensure_stream() {
            return;
        }
        self.run += 1;
        let mut s = self.shared.lock().unwrap();
        s.pos = from.max(0.0) * s.rate as f64;
        s.stop_at = to.map(|t| t * s.rate as f64);
        s.looped = None;
        s.playing = true;
    }

    /// Plays `from..to` (seconds) in a loop until stopped or another play starts.
    pub fn play_loop(&mut self, from: f64, to: f64) {
        if !self.ensure_stream() {
            return;
        }
        self.run += 1;
        let mut s = self.shared.lock().unwrap();
        let r = s.rate as f64;
        s.pos = from.max(0.0) * r;
        s.stop_at = None;
        s.looped = Some((from.max(0.0) * r, to * r));
        s.playing = true;
    }

    /// Moves the loop range while it plays (the person drags a bracket).
    pub fn set_loop_range(&mut self, from: f64, to: f64) {
        let mut s = self.shared.lock().unwrap();
        let r = s.rate as f64;
        if s.looped.is_some() {
            s.looped = Some((from.max(0.0) * r, to * r));
        }
    }

    /// The parts to jump over from now on (sorted removals in source frames).
    pub fn set_skips(&mut self, skips: Vec<Removal>) {
        let mut s = self.shared.lock().unwrap();
        if s.skips != skips {
            s.skips = skips;
        }
    }

    pub fn stop(&mut self) {
        self.run += 1;
        let mut s = self.shared.lock().unwrap();
        s.playing = false;
        s.looped = None;
    }

    pub fn toggle(&mut self) {
        // A test machine may have no sound device: the calls are what can be counted.
        #[cfg(test)]
        {
            self.toggles += 1;
        }
        if self.is_playing() {
            self.stop();
        } else if self.ensure_stream() {
            self.run += 1;
            let mut s = self.shared.lock().unwrap();
            s.stop_at = None;
            s.looped = None;
            s.playing = true;
        }
    }
}

/// Where playback goes from `p` (source frames): past a skipped part, and for a part
/// whose crossfade has begun, the offset to the audio after it and the gains of the
/// audio before and after the join.
fn route(skips: &[Removal], mut p: f64) -> (f64, Option<(f64, f32, f32)>) {
    for _ in 0..4 {
        let mut moved = false;
        for r in skips {
            let (ks, ke, h) = (r.start as f64, r.end as f64, (r.xfade / 2) as f64);
            if h > 0.0 && p >= ks - h && p < ks + h {
                let (go, gi) = r.gains(((p - (ks - h)) / (2.0 * h)) as f32);
                return (p, Some((ke - ks, go, gi)));
            }
            if p >= ks + h && p < ke + h {
                // Coming out of the crossfade: continue at the same point after the part.
                // Landing inside it (a seek): continue right after it.
                p = if p - (ks + h) < 4.0 { p + (ke - ks) } else { ke + h };
                moved = true;
                break;
            }
        }
        if !moved {
            break;
        }
    }
    (p, None)
}

fn open_stream(shared: Arc<Mutex<Shared>>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("No sound output found")?;
    let cfg = device.default_output_config().map_err(|e| e.to_string())?;
    let format = cfg.sample_format();
    let config: StreamConfig = cfg.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, shared),
        SampleFormat::I16 => build::<i16>(&device, config, shared),
        SampleFormat::U16 => build::<u16>(&device, config, shared),
        SampleFormat::I32 => build::<i32>(&device, config, shared),
        SampleFormat::F64 => build::<f64>(&device, config, shared),
        other => return Err(format!("Sound output format {other} is not supported")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

/// Writes the next block of the output and keeps its peaks. It runs in the audio
/// callback: no allocation and no lock of its own.
fn fill<T>(s: &mut Shared, data: &mut [T], out_ch: usize, out_rate: f64)
where
    T: SizedSample + FromSample<f32>,
{
    let step = s.rate as f64 / out_rate;
    let ch = s.channels;
    let frames = s.samples.len() / ch;
    for frame in data.chunks_mut(out_ch.max(1)) {
        let (mut l, mut r) = (0f32, 0f32);
        if s.playing {
            if let Some((a, b)) = s.looped {
                if s.pos >= b || s.pos < a - 1.0 {
                    s.pos = a;
                }
            }
            let (p, fade) = route(&s.skips, s.pos);
            s.pos = p;
            let i = p as usize;
            if i + 1 >= frames || s.stop_at.is_some_and(|e| p >= e) {
                s.playing = false;
                s.looped = None;
            } else {
                let at = |q: f64, c: usize| {
                    let i = q as usize;
                    if i + 1 >= frames {
                        return 0.0;
                    }
                    let k = (q - i as f64) as f32;
                    let v = |f: usize| s.samples[f * ch + c.min(ch - 1)];
                    v(i) * (1.0 - k) + v(i + 1) * k
                };
                l = at(p, 0);
                r = at(p, 1);
                if let Some((off, go, gi)) = fade {
                    l = l * go + at(p + off, 0) * gi;
                    r = r * go + at(p + off, 1) * gi;
                }
                s.pos += step;
            }
        }
        let sent = if out_ch == 1 { [(l + r) / 2.0; 2] } else { [l, r] };
        for (c, out) in frame.iter_mut().enumerate() {
            *out = T::from_sample(sent.get(c).copied().unwrap_or(0.0));
        }
        for (peak, v) in s.peaks.iter_mut().zip(sent) {
            *peak = peak.max(v.abs());
        }
    }
}

fn build<T>(device: &cpal::Device, config: StreamConfig, shared: Arc<Mutex<Shared>>) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let out_rate = config.sample_rate as f64;
    let out_ch = config.channels as usize;
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                fill(&mut shared.lock().unwrap(), data, out_ch, out_rate);
            },
            |e| eprintln!("audio: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playing_in_a_test_opens_no_sound_device() {
        // Without audio, so even a stream that did open would be silent.
        let mut p = Player::new();
        p.play_loop(1.0, 2.0);
        assert!(p.stream.is_none(), "no sound device");
        assert!(p.is_playing() && p.error.is_none());
        assert_eq!(p.position(), 1.0);
    }

    /// A player in the middle of playing a constant side: +0.5 left, -0.25 right.
    fn playing() -> Player {
        let mut p = Player::new();
        p.set_audio(Arc::new([0.5f32, -0.25].repeat(1000)), 2, 1000);
        p.play_range(0.0, None);
        p
    }

    fn block(p: &Player, out_ch: usize) -> Vec<f32> {
        let mut data = vec![9.0f32; 100 * out_ch];
        fill(&mut p.shared.lock().unwrap(), &mut data, out_ch, 1000.0);
        data
    }

    #[test]
    fn peaks_are_taken_once() {
        let p = playing();
        block(&p, 2);
        assert_eq!(p.take_peaks(), [0.5, 0.25]);
        assert_eq!(p.take_peaks(), [0.0, 0.0]);
    }

    #[test]
    fn peaks_keep_the_highest_of_several_blocks_and_are_what_is_sent() {
        let mut p = playing();
        block(&p, 2);
        p.stop();
        assert!(block(&p, 2).iter().all(|v| *v == 0.0), "silence while stopped");
        assert_eq!(p.take_peaks(), [0.5, 0.25]);
        // Mono gets the mix of both, more than two channels get silence on the rest.
        let p = playing();
        assert_eq!(block(&p, 1)[0], 0.125);
        assert_eq!(p.take_peaks(), [0.125, 0.125]);
        assert_eq!(block(&p, 6)[..6], [0.5, -0.25, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(p.take_peaks(), [0.5, 0.25]);
    }

    #[test]
    fn playback_jumps_over_a_part_like_the_export_cuts_it() {
        let skips = [Removal { start: 1000, end: 3000, xfade: 0, power: false }];
        assert_eq!(route(&skips, 999.0).0, 999.0);
        assert_eq!(route(&skips, 1000.0).0, 3000.0);
        assert_eq!(route(&skips, 1000.5).0, 3000.5);
        assert_eq!(route(&skips, 2500.0).0, 3000.0, "a seek into the part lands after it");
        // With a crossfade both sides sound together around the join.
        let skips = [Removal { start: 1000, end: 3000, xfade: 100, power: false }];
        let (p, f) = route(&skips, 975.0);
        assert_eq!(p, 975.0);
        let (off, go, gi) = f.unwrap();
        assert_eq!(off, 2000.0);
        assert!((gi - 0.25).abs() < 1e-6 && (go - 0.75).abs() < 1e-6);
        assert_eq!(route(&skips, 1050.0).0, 3050.0);
        // Unrelated sides (marked by hand): equal power, no dip in the middle.
        let skips = [Removal { start: 1000, end: 3000, xfade: 100, power: true }];
        let (_, go, gi) = route(&skips, 1000.0).1.unwrap();
        assert!((go * go + gi * gi - 1.0).abs() < 1e-5);
    }
}
