//! Faults: parts of a side that should not be heard, such as a skip where the needle
//! jumped back and a piece of the groove plays twice. They are a second kind of
//! region besides the tracks: a fault never cuts the side into tracks, it is left out
//! when playing (if wanted) and when exporting FLAC or WAV. The audio file itself is
//! never changed; the list lives in `<name>-faults.txt` beside the side, in the format
//! of an iZotope RX marker list, so RX can import it as regions too.
//!
//! Finding repeats: when the stylus jumps back by one revolution (1.8 s at 33⅓ rpm,
//! 1.33 s at 45 rpm), the same groove is played again, so the audio after the jump is
//! a near sample-exact copy of the audio one revolution before – the same music and
//! even the same crackle. Musicians never repeat themselves that exactly, so a
//! strong waveform match at a lag of a few seconds is a reliable sign.
//!
//! 1. A coarse search on a whitened mono copy at about 1 kHz: every half second, the
//!    next half second is compared with everything 0.35–4 s before it (normalised
//!    cross-correlation via FFT).
//! 2. Every promising match is checked at the full sample rate (whitened, so crackle
//!    and treble count as much as the bass), which also gives the lag to the sample.
//! 3. Matches at the same lag are joined; the start of the repetition is found with
//!    short windows, and the region to leave out is one or more whole lags long, so
//!    the audio before and after it joins seamlessly.

use std::path::{Path, PathBuf};

use crate::audio::AudioData;

/// How a fault was found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The needle jumped back: the audio repeats after `lag` seconds.
    Repeat { lag: f64 },
    /// Marked by hand.
    Manual,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub start: f64,
    pub end: f64,
    pub kind: Kind,
    /// Left out when playing (if that is switched on) and when exporting.
    pub remove: bool,
    /// Crossfade at the join, in milliseconds (0 = a hard, sample-exact cut).
    pub xfade_ms: f32,
    /// How similar the repetition was (0–1); 0 for a hand-made fault.
    pub score: f32,
}

/// Default crossfade at a join: long enough to hide a step in the waveform, short
/// enough not to smear a transient.
pub const DEFAULT_XFADE_MS: f32 = 10.0;

impl Fault {
    pub fn manual(start: f64, end: f64) -> Self {
        Self { start, end, kind: Kind::Manual, remove: true, xfade_ms: DEFAULT_XFADE_MS, score: 0.0 }
    }

    pub fn len(&self) -> f64 {
        self.end - self.start
    }

    pub fn lag(&self) -> Option<f64> {
        match self.kind {
            Kind::Repeat { lag } => Some(lag),
            Kind::Manual => None,
        }
    }

    /// A short description: "Repeat 1.803 s (94 %)" or "By hand".
    pub fn describe(&self) -> String {
        match self.kind {
            Kind::Repeat { lag } => format!("Repeat {lag:.3} s ({:.0} %)", self.score * 100.0),
            Kind::Manual => "By hand".into(),
        }
    }
}

/// A part to leave out, in source frames, with its crossfade length in frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Removal {
    pub start: usize,
    pub end: usize,
    pub xfade: usize,
}

/// The faults to leave out as sorted, non-overlapping removals in frames.
pub fn removals(faults: &[Fault], rate: u32, frames: usize) -> Vec<Removal> {
    let mut v: Vec<Removal> = faults
        .iter()
        .filter(|f| f.remove && f.end > f.start)
        .map(|f| {
            let s = ((f.start * rate as f64).round().max(0.0) as usize).min(frames);
            let e = ((f.end * rate as f64).round().max(0.0) as usize).min(frames);
            Removal { start: s, end: e, xfade: (f.xfade_ms.max(0.0) as f64 / 1000.0 * rate as f64) as usize }
        })
        .filter(|r| r.end > r.start)
        .collect();
    v.sort_by_key(|r| r.start);
    // Overlapping faults become one removal.
    let mut out: Vec<Removal> = Vec::with_capacity(v.len());
    for r in v {
        match out.last_mut() {
            Some(l) if r.start <= l.end => {
                l.end = l.end.max(r.end);
                l.xfade = l.xfade.max(r.xfade);
            }
            _ => out.push(r),
        }
    }
    out
}

/// The interleaved samples of frames `f0..f1` with the removals left out. At every
/// join the end of the audio before and the start of the audio after are crossfaded
/// (equal gain, centred on the join); with no crossfade the samples are copied
/// unchanged, so FLAC or WAV stay bit-exact apart from the left-out part.
pub fn render(samples: &[f32], ch: usize, f0: usize, f1: usize, removals: &[Removal]) -> Vec<f32> {
    let frames = samples.len() / ch.max(1);
    let f1 = f1.min(frames);
    let at = |f: usize, c: usize| samples.get(f * ch + c).copied().unwrap_or(0.0);
    let mut out = Vec::with_capacity((f1.saturating_sub(f0)) * ch);
    let mut f = f0;
    let inside: Vec<&Removal> = removals.iter().filter(|r| r.end > f0 && r.start < f1).collect();
    for r in inside {
        if r.start <= f {
            // The slice starts inside a removed part.
            f = f.max(r.end);
            continue;
        }
        // Half the crossfade on each side of the join, limited by what is there.
        let half = (r.xfade / 2).min(r.start - f).min(f1.saturating_sub(r.end)).min(r.start.saturating_sub(f0));
        let keep_to = r.start - half;
        for k in f..keep_to {
            for c in 0..ch {
                out.push(at(k, c));
            }
        }
        let n = 2 * half;
        for u in 0..n {
            let g = (u as f32 + 0.5) / n as f32;
            for c in 0..ch {
                out.push(at(keep_to + u, c) * (1.0 - g) + at(r.end - half + u, c) * g);
            }
        }
        f = r.end + half;
    }
    for k in f..f1 {
        for c in 0..ch {
            out.push(at(k, c));
        }
    }
    out
}

// ------------------------------------------------------------------ the list file

/// `<name>-faults.txt` beside the side.
pub fn list_path(audio: &Path) -> PathBuf {
    let stem = audio.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    audio.with_file_name(format!("{stem}-faults.txt"))
}

fn rx_time(t: f64) -> String {
    let units = (t.max(0.0) * 1e8).round() as u64;
    let secs = units / 100_000_000;
    format!("{:02}:{:02}:{:02},{:08}", secs / 3600, (secs / 60) % 60, secs % 60, units % 100_000_000)
}

/// The list as an RX marker file ("Time" format). The name column keeps what RX has no
/// field for: `Fault 01 [remove] [repeat 1.80300 s] [xfade 10 ms] [score 94]`.
pub fn list_text(faults: &[Fault]) -> String {
    let mut s = String::from("Marker file version: 1\r\nTime format: Time\r\n");
    for (i, f) in faults.iter().enumerate() {
        let mut name = format!("Fault {:02} [{}]", i + 1, if f.remove { "remove" } else { "keep" });
        if let Kind::Repeat { lag } = f.kind {
            name.push_str(&format!(" [repeat {lag:.5} s] [score {:.0}]", f.score * 100.0));
        }
        name.push_str(&format!(" [xfade {} ms]", f.xfade_ms.round() as i64));
        s.push_str(&format!("{name}\t{}\t{}\t\r\n", rx_time(f.start), rx_time(f.end)));
    }
    s
}

fn parse_time(t: &str) -> Option<f64> {
    let t = t.trim();
    let (hms, frac) = match t.find([',', '.']) {
        Some(p) => (&t[..p], &t[p + 1..]),
        None => (t, ""),
    };
    let p: Vec<i64> = hms.split(':').map(|x| x.trim().parse().ok()).collect::<Option<Vec<_>>>()?;
    let whole = match p.as_slice() {
        [h, m, s] => h * 3600 + m * 60 + s,
        [m, s] => m * 60 + s,
        [s] => *s,
        _ => return None,
    };
    let f: f64 = if frac.is_empty() { 0.0 } else { format!("0.{frac}").parse().ok()? };
    Some(whole as f64 + f)
}

/// Reads a fault list (also a plain RX marker export: every region becomes a fault
/// to remove; single markers are skipped).
pub fn parse_list(text: &str) -> Result<Vec<Fault>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines();
    if !lines.next().unwrap_or("").starts_with("Marker file version") {
        return Err("Not a marker list (the first line must be \"Marker file version: 1\")".into());
    }
    if !lines.next().unwrap_or("").contains("Time") {
        return Err("The marker list must use the \"Time\" format".into());
    }
    let tag = |name: &str, key: &str| -> Option<String> {
        let i = name.find(&format!("[{key}"))?;
        let rest = &name[i + key.len() + 1..];
        Some(rest[..rest.find(']')?].trim().to_string())
    };
    let mut out = Vec::new();
    for line in lines {
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() < 3 || c[1].trim().is_empty() || c[2].trim().is_empty() {
            continue;
        }
        let a = parse_time(c[1]).ok_or_else(|| format!("Time not readable: {}", line.trim()))?;
        let b = parse_time(c[2]).ok_or_else(|| format!("Time not readable: {}", line.trim()))?;
        if b <= a {
            continue;
        }
        let name = c[0];
        let lag = tag(name, "repeat").and_then(|v| v.trim_end_matches('s').trim().parse::<f64>().ok());
        out.push(Fault {
            start: a,
            end: b,
            kind: lag.map_or(Kind::Manual, |lag| Kind::Repeat { lag }),
            remove: !name.contains("[keep]"),
            xfade_ms: tag(name, "xfade").and_then(|v| v.trim_end_matches("ms").trim().parse().ok()).unwrap_or(DEFAULT_XFADE_MS),
            score: tag(name, "score").and_then(|v| v.parse::<f32>().ok()).map_or(0.0, |s| s / 100.0),
        });
    }
    out.sort_by(|x, y| x.start.total_cmp(&y.start));
    Ok(out)
}

// ------------------------------------------------------------------ finding repeats

/// Coarse search rate (Hz) and the analysed lags (seconds).
const COARSE_RATE: f64 = 1000.0;
const LAG_MIN: f64 = 0.35;
const LAG_MAX: f64 = 4.0;
/// Probe window and step of the coarse search (seconds).
const PROBE: f64 = 0.5;
/// A coarse match at least this similar is checked at the full rate.
const COARSE_MIN: f32 = 0.5;
/// A repeat needs this full-rate similarity (whitened waveform).
const FINE_MIN: f32 = 0.6;

/// Time of one turn at 33⅓, 45 and 78 rpm (seconds). A stylus that jumps back lands in
/// a groove one (or two) turns earlier, so a skip repeats whole turns. Music that
/// happens to repeat at another lag is no skip.
const TURNS: [f64; 3] = [1.8, 60.0 / 45.0, 60.0 / 78.0];
/// Speed deviation still accepted: turntables keep their speed within about 1 %.
const SPEED_TOLERANCE: f64 = 0.015;

/// Whether a lag (seconds) is one or two turns at one of the usual speeds.
pub fn plausible_lag(lag: f64) -> bool {
    TURNS.iter().any(|turn| {
        let k = (lag / turn).round();
        (1.0..=2.0).contains(&k) && (lag - k * turn).abs() <= SPEED_TOLERANCE * k * turn
    })
}

/// First difference: whitens the spectrum a little, so the bass does not dominate the
/// comparison (a held bass note would otherwise match at many lags).
fn whiten(x: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(x.len());
    let mut prev = 0.0;
    for v in x {
        out.push(v - prev);
        prev = *v;
    }
    out
}

/// Normalised correlation of two equally long pieces.
fn ncc(a: &[f32], b: &[f32]) -> f32 {
    let (mut ab, mut aa, mut bb) = (0f64, 0f64, 0f64);
    for (x, y) in a.iter().zip(b) {
        ab += (*x as f64) * (*y as f64);
        aa += (*x as f64) * (*x as f64);
        bb += (*y as f64) * (*y as f64);
    }
    if aa <= 1e-12 || bb <= 1e-12 { 0.0 } else { (ab / (aa * bb).sqrt()) as f32 }
}

/// A coarse candidate: probe start and lag (coarse samples).
struct Coarse {
    at: usize,
    lag: usize,
}

fn coarse_search(x: &[f32], rate: f64, progress: &dyn Fn(f32)) -> Vec<Coarse> {
    let w = (PROBE * COARSE_RATE) as usize;
    let lmin = (LAG_MIN * COARSE_RATE) as usize;
    let lmax = (LAG_MAX * COARSE_RATE) as usize;
    let span = lmax - lmin + w;
    let n = (span + w).next_power_of_two();
    // Running energy for the normalisation of every window.
    let mut cum = Vec::with_capacity(x.len() + 1);
    cum.push(0f64);
    for v in x {
        cum.push(cum.last().unwrap() + (*v as f64) * (*v as f64));
    }
    let energy = |a: usize, len: usize| cum[a + len] - cum[a];
    // Windows quieter than this are pauses or groove noise: no music to compare.
    let mut probe_e: Vec<f64> = (lmax..x.len().saturating_sub(w)).step_by(w).map(|i| energy(i, w)).collect();
    if probe_e.is_empty() {
        return Vec::new();
    }
    probe_e.sort_by(|a, b| a.total_cmp(b));
    let quiet = probe_e[probe_e.len() * 3 / 4] * 0.02;

    // Only lags of whole turns count (see `plausible_lag`).
    let allowed: Vec<bool> = (0..=(lmax - lmin)).map(|o| plausible_lag((lmax - o) as f64 / rate)).collect();
    let mut out = Vec::new();
    let (mut xr, mut xi, mut yr, mut yi) = (vec![0f32; n], vec![0f32; n], vec![0f32; n], vec![0f32; n]);
    let positions: Vec<usize> = (lmax..x.len().saturating_sub(w)).step_by(w / 2).collect();
    for (k, &i) in positions.iter().enumerate() {
        if k % 64 == 0 {
            progress(k as f32 / positions.len() as f32);
        }
        let ex = energy(i, w);
        if ex < quiet {
            continue;
        }
        xr.fill(0.0);
        xi.fill(0.0);
        yr.fill(0.0);
        yi.fill(0.0);
        xr[..w].copy_from_slice(&x[i..i + w]);
        let y0 = i - lmax;
        yr[..span].copy_from_slice(&x[y0..y0 + span]);
        crate::app::fft_in_place(&mut xr, &mut xi);
        crate::app::fft_in_place(&mut yr, &mut yi);
        // conj(X)·Y, then the inverse transform as conj(FFT(conj(.))).
        for j in 0..n {
            let (a, b, c, d) = (xr[j], -xi[j], yr[j], yi[j]);
            yr[j] = a * c - b * d;
            yi[j] = -(a * d + b * c);
        }
        crate::app::fft_in_place(&mut yr, &mut yi);
        let mut best = (0usize, f32::MIN);
        for o in 0..=(lmax - lmin) {
            if !allowed[o] {
                continue;
            }
            let c = yr[o] / n as f32;
            let ey = energy(y0 + o, w);
            if ey <= 1e-12 {
                continue;
            }
            let s = (c as f64 / (ex * ey).sqrt()) as f32;
            if s > best.1 {
                best = (o, s);
            }
        }
        if best.1 >= COARSE_MIN {
            out.push(Coarse { at: i, lag: lmax - best.0 });
        }
    }
    progress(1.0);
    out
}

/// The surface noise repeats too: the same groove carries the same crackle and hiss,
/// while music that repeats itself (even a sample-exact loop pressed on a record) sits
/// in a different stretch of groove with different noise. Compared on the treble
/// (third difference), a skip stays alike, a musical repeat hardly.
const TREBLE_MIN: f32 = 0.35;

/// Frames `from..from + len` of the side as a mono mix, differenced `order` times
/// (1 = whitened, 3 = mostly treble). Read on demand, so no copy of the whole side.
fn seg(a: &AudioData, from: usize, len: usize, order: usize) -> Vec<f32> {
    let ch = a.channels.max(1);
    let frames = a.frames();
    let lead = order.min(from);
    let (f0, f1) = (from - lead, (from + len).min(frames));
    let mut x: Vec<f32> = (f0..f1).map(|f| a.samples[f * ch..f * ch + ch].iter().sum::<f32>() / ch as f32).collect();
    for _ in 0..order {
        x = whiten(&x);
    }
    let mut out: Vec<f32> = x.into_iter().skip(lead).collect();
    out.resize(len, 0.0);
    out
}

/// Similarity of the piece at `at` with the one `lag` before it (both `len` frames).
fn sim(a: &AudioData, at: usize, lag: usize, len: usize, order: usize) -> f32 {
    if at < lag || at + len > a.frames() {
        return 0.0;
    }
    ncc(&seg(a, at, len, order), &seg(a, at - lag, len, order))
}

/// The best lag (frames) within `radius` of `lag_est` for the window at `at`, and its
/// similarity (whitened full-rate waveform).
fn refine(a: &AudioData, at: usize, len: usize, lag_est: usize, radius: usize) -> Option<(usize, f32)> {
    if at + len > a.frames() || lag_est + radius > at {
        return None;
    }
    let x = seg(a, at, len, 1);
    let base = at - lag_est - radius;
    let y = seg(a, base, len + 2 * radius, 1);
    let mut best: Option<(usize, f32)> = None;
    for o in 0..=2 * radius {
        let s = ncc(&x, &y[o..o + len]);
        if best.is_none_or(|b| s > b.1) {
            best = Some((at - (base + o), s));
        }
    }
    best
}

/// Finds the places where the audio repeats itself after a short lag (a skip back).
/// `progress` gets 0..1. Takes a few seconds for a whole side.
pub fn find_repeats(a: &AudioData, progress: &dyn Fn(f32)) -> Vec<Fault> {
    let rate = a.rate as f64;
    let ch = a.channels.max(1);
    // Coarse copy: block averages of the mono mix (a crude low-pass), then whitened.
    let d = ((rate / COARSE_RATE).round() as usize).max(1);
    let coarse: Vec<f32> = a.samples.chunks(d * ch).map(|b| b.iter().sum::<f32>() / b.len() as f32).collect();
    let coarse = whiten(&coarse);
    let cr = rate / d as f64;
    let cands = coarse_search(&coarse, cr, &|p| progress(p * 0.8));
    drop(coarse);

    // Check every candidate at the full rate; keep (time s, lag frames, similarity).
    let win = (0.3 * rate) as usize;
    let mut hits: Vec<(f64, usize, f32)> = Vec::new();
    for (k, c) in cands.iter().enumerate() {
        progress(0.8 + 0.15 * k as f32 / cands.len().max(1) as f32);
        let at = ((c.at as f64 / cr) * rate) as usize + (0.1 * rate) as usize;
        let lag_est = ((c.lag as f64 / cr) * rate).round() as usize;
        if let Some((lag, s)) = refine(a, at, win, lag_est, (2.5 * d as f64) as usize + 2) {
            if s >= FINE_MIN && plausible_lag(lag as f64 / rate) {
                hits.push((at as f64 / rate, lag, s));
            }
        }
    }

    // Matches close in time with (almost) the same lag belong to one skip.
    hits.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut groups: Vec<Vec<(f64, usize, f32)>> = Vec::new();
    for h in hits {
        let joined = groups.last_mut().is_some_and(|g| {
            let l = g.last().unwrap();
            let same_lag = (l.1 as f64 - h.1 as f64).abs() <= 0.004 * rate;
            if h.0 - l.0 <= PROBE * 1.6 && same_lag {
                g.push(h);
                true
            } else {
                false
            }
        });
        if !joined {
            groups.push(vec![h]);
        }
    }

    let short = (0.03 * rate) as usize;
    let step = (0.01 * rate) as usize;
    let frames = a.frames();
    let debug = std::env::var_os("VINYL_SLICER_DEBUG_SKIPS").is_some();
    let mut out: Vec<Fault> = Vec::new();
    for g in groups {
        let best = g.iter().copied().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        let score = best.2;
        let lag = best.1;
        let treble = sim(a, (best.0 * rate) as usize, lag, win, 3);
        if debug {
            eprintln!("debug skip at {:.2} s lag {:.4} s score {:.2} treble {:.2} probes {}", best.0, lag as f64 / rate, score, treble, g.len());
        }
        // One weak match is not enough; a strong one is. The noise must repeat too.
        if (g.len() < 2 && score < 0.75) || treble < TREBLE_MIN {
            continue;
        }
        let smooth = |t: usize| (sim(a, t, lag, short, 1) + sim(a, t + step, lag, short, 1) + sim(a, t + 2 * step, lag, short, 1)) / 3.0;
        // Where the repetition begins: walk back from the first match while it holds.
        let mut t0 = (g[0].0 * rate) as usize;
        while t0 > lag + step && smooth(t0 - step) > 0.45 {
            t0 -= step;
        }
        // Where it ends: walk on from the last match while it holds.
        let mut t1 = (g.last().unwrap().0 * rate) as usize + win;
        while t1 + 3 * step + short < frames && smooth(t1) > 0.45 {
            t1 += step;
        }        let lag_s = lag as f64 / rate;
        let run = (t1.saturating_sub(t0)) as f64 / rate;
        // Leave out whole lags, starting a little before the jump so its click goes too;
        // any start up to one lag before the jump joins seamlessly.
        let margin = (0.15f64).min(lag_s * 0.4);
        let reps = (((run + margin) / lag_s) + 0.15).floor().max(1.0);
        let start = (t0 as f64 / rate - margin).max(0.0);
        let end = start + reps * lag_s;
        // The needle jumped back again right after (a groove played three times): one
        // fault, whole lags long.
        if let Some(prev) = out.last_mut() {
            let same_lag = prev.lag().is_some_and(|l| (l - lag_s).abs() <= 0.004);
            if same_lag && start < prev.end + lag_s * 0.5 {
                let l = prev.lag().unwrap();
                let n = ((end - prev.start) / l).round().max(1.0);
                prev.end = prev.start + n * l;
                prev.score = prev.score.max(score);
                continue;
            }
            if start < prev.end {
                continue;
            }
        }
        out.push(Fault { start, end, kind: Kind::Repeat { lag: lag_s }, remove: true, xfade_ms: DEFAULT_XFADE_MS, score });
    }
    progress(1.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minute of noise-like "music" (filtered noise under a changing envelope,
    /// never repeating) at 44.1 kHz stereo; with `skip`, the needle jumps back by
    /// `lag` seconds at `jump_at` and that piece plays again.
    fn music(skip: Option<(f64, f64)>) -> (AudioData, Vec<f32>) {
        let rate = 44_100u32;
        let n = 60 * rate as usize;
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f32 / (1u64 << 53) as f32 * 2.0 - 1.0
        };
        let mut orig = Vec::with_capacity(n * 2);
        let (mut lo, mut env) = (0f32, 0.3f32);
        for i in 0..n {
            if i % 2205 == 0 {
                env = 0.15 + 0.35 * (rnd() + 1.0) / 2.0;
            }
            lo = 0.92 * lo + 0.08 * rnd();
            let v = (lo * 3.0 + rnd() * 0.15) * env;
            orig.push(v);
            orig.push(v * 0.9);
        }
        let mut s = orig.clone();
        if let Some((jump_at, lag)) = skip {
            let j = (jump_at * rate as f64) as usize;
            let l = (lag * rate as f64).round() as usize;
            s = Vec::with_capacity(orig.len() + l * 2);
            s.extend_from_slice(&orig[..j * 2]);
            s.extend_from_slice(&orig[(j - l) * 2..]);
        }
        let a = AudioData { rate, channels: 2, bits: 16, samples: std::sync::Arc::new(s), name: "test".into(), path: None };
        (a, orig)
    }

    #[test]
    fn a_skip_back_is_found_and_removing_it_restores_the_original() {
        let (a, orig) = music(Some((20.0, 1.8)));
        let found = find_repeats(&a, &|_| {});
        assert_eq!(found.len(), 1, "{found:?}");
        let f = &found[0];
        let lag = f.lag().unwrap();
        assert!((lag - 1.8).abs() < 0.0005, "lag {lag}");
        assert!(f.start <= 20.0 && f.end >= 20.0, "the jump lies inside: {f:?}");
        assert!((f.len() - 1.8).abs() < 0.001);
        // Without crossfade the side minus the fault equals the side before the skip.
        let mut f0 = f.clone();
        f0.xfade_ms = 0.0;
        let r = removals(&[f0], a.rate, a.frames());
        let out = render(&a.samples, a.channels, 0, a.frames(), &r);
        assert_eq!(out.len(), orig.len());
        let diff = out.iter().zip(orig.iter()).map(|(x, y)| (x - y).abs()).fold(0f32, f32::max);
        assert!(diff < 1e-6, "max difference {diff}");
    }

    #[test]
    fn a_skip_at_45_rpm_is_found_too_and_clean_music_has_none() {
        let (a, _) = music(Some((30.0, 60.0 / 45.0)));
        let found = find_repeats(&a, &|_| {});
        assert_eq!(found.len(), 1, "{found:?}");
        assert!((found[0].lag().unwrap() - 1.3333).abs() < 0.001);
        let (clean, _) = music(None);
        assert!(find_repeats(&clean, &|_| {}).is_empty());
    }

    #[test]
    fn only_whole_turns_count_as_a_skip() {
        for lag in [1.8, 3.6, 1.3333, 0.7692, 1.5385, 1.82] {
            assert!(plausible_lag(lag), "{lag}");
        }
        for lag in [0.4, 1.0, 1.6, 2.2, 3.0, 1.9] {
            assert!(!plausible_lag(lag), "{lag}");
        }
    }
    #[test]
    fn render_crossfades_and_keeps_the_rest_unchanged() {
        let s: Vec<f32> = (0..1000).map(|i| i as f32).collect();
        let r = [Removal { start: 400, end: 600, xfade: 0 }];
        let out = render(&s, 1, 0, 1000, &r);
        assert_eq!(out.len(), 800);
        assert_eq!(out[399], 399.0);
        assert_eq!(out[400], 600.0);
        let r = [Removal { start: 400, end: 600, xfade: 20 }];
        let out = render(&s, 1, 0, 1000, &r);
        assert_eq!(out.len(), 800);
        assert_eq!(out[389], 389.0);
        assert_eq!(out[410], 610.0);
        // A slice that begins inside a removed part starts after it.
        let out = render(&s, 1, 500, 700, &[Removal { start: 400, end: 600, xfade: 0 }]);
        assert_eq!(out[0], 600.0);
        assert_eq!(out.len(), 100);
    }

    #[test]
    fn the_list_survives_a_round_trip_and_reads_plain_rx_regions() {
        let f = vec![
            Fault { start: 83.4567, end: 85.2597, kind: Kind::Repeat { lag: 1.80300 }, remove: true, xfade_ms: 10.0, score: 0.94 },
            Fault { start: 120.0, end: 120.25, kind: Kind::Manual, remove: false, xfade_ms: 0.0, score: 0.0 },
        ];
        let back = parse_list(&list_text(&f)).unwrap();
        assert_eq!(back.len(), 2);
        assert!((back[0].start - 83.4567).abs() < 1e-6 && (back[0].end - 85.2597).abs() < 1e-6);
        assert_eq!(back[0].kind, Kind::Repeat { lag: 1.803 });
        assert!((back[0].score - 0.94).abs() < 1e-6);
        assert!(!back[1].remove && back[1].xfade_ms == 0.0 && back[1].kind == Kind::Manual);
        let rx = "Marker file version: 1\r\nTime format: Time\r\nRegion 1\t00:01:00,50000000\t00:01:01,00000000\t\r\nMarker 2\t00:02:00,00000000\t\t\r\n";
        let r = parse_list(rx).unwrap();
        assert_eq!(r.len(), 1);
        assert!(r[0].remove && (r[0].start - 60.5).abs() < 1e-9);
        assert!(parse_list("hello").is_err());
    }
}
