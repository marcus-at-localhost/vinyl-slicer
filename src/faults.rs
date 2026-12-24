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
//!    and treble count as much as the bass) in 50 ms pieces, each allowed to drift a
//!    little: wow makes a turn up to a millisecond longer or shorter, which would blur
//!    one long comparison. The treble (surface noise) must repeat too.
//! 3. From there the repetition is followed back to the first jump and on to where the
//!    needle went on, again with the drifting lag, however many times the groove
//!    played. The region to leave out covers whole turns, starts before the first
//!    jump, and ends where the groove at its start comes round again (found to the
//!    sample), so the audio before and after it joins seamlessly.
//!
//! A forward jump (music missing) repeats nothing and is not found: its thump looks
//! like a bass drum to any level detector. It is marked by hand and joined with an
//! equal-power crossfade.

use std::path::{Path, PathBuf};

use crate::audio::AudioData;

/// How a fault was found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The needle jumped back: the audio repeats after `lag` seconds.
    Repeat { lag: f64 },
    /// A short, loud knock in the low end, mostly in the lateral (mono) direction: the
    /// needle landing after a jump (forward: music missing) or a deep scratch. `db` is
    /// how far it rises above the music around it.
    Thump { db: f32 },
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
            Kind::Thump { .. } | Kind::Manual => None,
        }
    }
}

/// A part to leave out, in source frames, with its crossfade length in frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Removal {
    pub start: usize,
    pub end: usize,
    pub xfade: usize,
    /// Equal-power crossfade: the two sides of the join are unrelated (a part marked by
    /// hand, e.g. where the needle jumped forward and music is missing), so equal gain
    /// would dip in the middle. A skip back joins the same groove: equal gain.
    pub power: bool,
}

impl Removal {
    /// Gains of the audio before and after the join at `g` (0..1) through the crossfade.
    pub fn gains(&self, g: f32) -> (f32, f32) {
        if self.power {
            let a = g * std::f32::consts::FRAC_PI_2;
            (a.cos(), a.sin())
        } else {
            (1.0 - g, g)
        }
    }
}

/// The faults to leave out as sorted, non-overlapping removals in frames.
pub fn removals(faults: &[Fault], rate: u32, frames: usize) -> Vec<Removal> {
    let mut v: Vec<Removal> = faults
        .iter()
        .filter(|f| f.remove && f.end > f.start)
        .map(|f| {
            let s = ((f.start * rate as f64).round().max(0.0) as usize).min(frames);
            let e = ((f.end * rate as f64).round().max(0.0) as usize).min(frames);
            let xfade = (f.xfade_ms.max(0.0) as f64 / 1000.0 * rate as f64) as usize;
            Removal { start: s, end: e, xfade, power: f.lag().is_none() }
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
                l.power |= r.power;
            }
            _ => out.push(r),
        }
    }
    out
}

/// The interleaved samples of frames `f0..f1` with the removals left out. At every
/// join the end of the audio before and the start of the audio after are crossfaded
/// (centred on the join, see [`Removal::gains`]); with no crossfade the samples are
/// copied unchanged, so FLAC or WAV stay bit-exact apart from the left-out part.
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
            let (go, gi) = r.gains((u as f32 + 0.5) / n as f32);
            for c in 0..ch {
                out.push(at(keep_to + u, c) * go + at(r.end - half + u, c) * gi);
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
        match f.kind {
            Kind::Repeat { lag } => name.push_str(&format!(" [repeat {lag:.5} s] [score {:.0}]", f.score * 100.0)),
            Kind::Thump { db } => name.push_str(&format!(" [thump {db:.1} dB]")),
            Kind::Manual => {}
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
    let p: Vec<f64> = hms.split(':').map(|x| x.trim().parse::<i64>().ok().map(|v| v as f64)).collect::<Option<Vec<_>>>()?;
    let whole = match p.as_slice() {
        [h, m, s] => h * 3600.0 + m * 60.0 + s,
        [m, s] => m * 60.0 + s,
        [s] => *s,
        _ => return None,
    };
    if !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let f: f64 = if frac.is_empty() { 0.0 } else { format!("0.{frac}").parse().ok()? };
    Some(whole + f)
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
        // Values that cannot be, written by hand, count as not there.
        let lag = tag(name, "repeat").and_then(|v| v.trim_end_matches('s').trim().parse::<f64>().ok()).filter(|v| v.is_finite() && *v >= LAG_MIN);
        out.push(Fault {
            start: a,
            end: b,
            kind: match (lag, tag(name, "thump").and_then(|v| v.trim_end_matches("dB").trim().parse::<f32>().ok()).filter(|v| v.is_finite())) {
                (Some(lag), _) => Kind::Repeat { lag },
                (None, Some(db)) => Kind::Thump { db },
                _ => Kind::Manual,
            },
            remove: !name.contains("[keep]"),
            xfade_ms: tag(name, "xfade")
                .and_then(|v| v.trim_end_matches("ms").trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(DEFAULT_XFADE_MS),
            score: tag(name, "score").and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).map_or(0.0, |s| s / 100.0),
        });
    }
    out.sort_by(|x, y| x.start.total_cmp(&y.start));
    Ok(out)
}

/// `list` in time order, within a side of `dur` seconds and without overlaps, and how
/// many of it are left with nothing: beyond the side or inside another fault. Where two
/// overlap, one that is left out keeps its part against one that is kept, else the
/// earlier one, so that the same audio is left out as before.
pub fn fit(mut list: Vec<Fault>, dur: f64) -> (Vec<Fault>, usize) {
    let all = list.len();
    list.sort_by(|x, y| x.start.total_cmp(&y.start));
    let mut out: Vec<Fault> = Vec::with_capacity(all);
    for mut f in list {
        f.start = f.start.max(0.0);
        f.end = f.end.min(dur);
        while let Some(last) = out.last_mut().filter(|l| l.end > f.start) {
            if last.remove || !f.remove {
                f.start = last.end;
                break;
            }
            last.end = f.start;
            if last.end > last.start {
                break;
            }
            out.pop();
        }
        if f.end > f.start {
            out.push(f);
        }
    }
    let missing = all - out.len();
    (out, missing)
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

/// Like [`refine`], but in 50 ms pieces that may each shift a little: within 0.3 s the
/// turn drifts by up to half a millisecond (wow), which blurs one long comparison of the
/// treble. Returns the lag at the best piece, the mean similarity (whitened) and the
/// mean similarity of the treble (each piece at its own lag).
fn refine_drift(a: &AudioData, at: usize, len: usize, lag_est: usize, radius: usize) -> Option<(usize, f32, f32)> {
    let rate = a.rate as f64;
    let sub = (FOLLOW_WIN * rate) as usize;
    let k = (len / sub).max(1);
    let first: Vec<(usize, f32)> = (0..k).map(|j| refine(a, at + j * sub, sub, lag_est, radius)).collect::<Option<_>>()?;
    let (jb, &(anchor, _)) = first.iter().enumerate().max_by(|x, y| x.1.1.total_cmp(&y.1.1))?;
    let drift = ((0.0003 * rate) as usize).max(2);
    let (mut s, mut tr) = (0f32, 0f32);
    for j in 0..k {
        let (l, sj) = if j == jb { first[j] } else { refine(a, at + j * sub, sub, anchor, drift * (j.abs_diff(jb) + 1))? };
        s += sj;
        tr += sim(a, at + j * sub, l, sub, 3);
    }
    Some((anchor, s / k as f32, tr / k as f32))
}

/// Everything "Find skips" looks for: skips back (repeats) and thumps, in time order.
/// A thump inside a repeat is the needle landing after that jump and is left to it.
pub fn find_faults(a: &AudioData, progress: &dyn Fn(f32)) -> Vec<Fault> {
    let mut out = find_repeats(a, &|p| progress(p * 0.9));
    let thumps = find_thumps(a);
    for t in thumps {
        if !out.iter().any(|f| t.start < f.end && t.end > f.start) {
            out.push(t);
        }
    }
    out.sort_by(|x, y| x.start.total_cmp(&y.start));
    progress(1.0);
    out
}

/// Block length of the thump search (seconds) and the cut-off of its low-pass (Hz).
const THUMP_BLOCK: f64 = 0.005;
const THUMP_LOWPASS: f64 = 150.0;
/// A thump rises at least this far above the music before it (low end, dB) …
const THUMP_MIN_DB: f32 = 19.0;
/// … lasts no longer than this (seconds; a bass drum rings far longer) …
const THUMP_MAX_LEN: f64 = 0.04;
/// … and is at least this much stronger in the mid (lateral) than in the side
/// (vertical) channel, compared with the music around it (dB).
const THUMP_MONO_DB: f32 = 10.0;

/// Finds thumps: the needle knocked sideways – landing after a jump or hitting a deep
/// scratch. In a recording it is a single hard stroke in the low end, 20 dB and more
/// above the music, that rings out within about 25 ms while the music goes on at the
/// level it had. Measured on real sides, a bass drum or a plosive is either far
/// weaker than that against its surroundings, rings much longer, or spreads into the
/// side channel; a needle knock is lateral, so it shows almost only in the mid.
pub fn find_thumps(a: &AudioData) -> Vec<Fault> {
    let rate = a.rate as f64;
    let ch = a.channels.max(1);
    let b = ((THUMP_BLOCK * rate).round() as usize).max(1);
    let n = a.frames() / b;
    if n < 300 {
        return Vec::new();
    }
    // Low end of mid and side, as RMS per block (two one-pole low-passes).
    let k = (-std::f64::consts::TAU * THUMP_LOWPASS / rate).exp() as f32;
    let (mut m1, mut m2, mut s1, mut s2) = (0f32, 0f32, 0f32, 0f32);
    let (mut mid, mut side) = (vec![0f32; n], vec![0f32; n]);
    for blk in 0..n {
        let (mut em, mut es) = (0f64, 0f64);
        for f in blk * b..(blk + 1) * b {
            let s = &a.samples[f * ch..f * ch + ch];
            let (m, d) = if ch >= 2 { ((s[0] + s[1]) * 0.5, (s[0] - s[1]) * 0.5) } else { (s[0], 0.0) };
            m1 = k * m1 + (1.0 - k) * m;
            m2 = k * m2 + (1.0 - k) * m1;
            s1 = k * s1 + (1.0 - k) * d;
            s2 = k * s2 + (1.0 - k) * s1;
            em += (m2 * m2) as f64;
            es += (s2 * s2) as f64;
        }
        mid[blk] = (em / b as f64).sqrt() as f32;
        side[blk] = (es / b as f64).sqrt() as f32;
    }
    // The level around a block: the median over half a second, every 50 ms.
    let (win, every) = (100usize, 10usize);
    let medians = |v: &[f32]| -> Vec<f32> {
        (0..n.div_ceil(every))
            .map(|c| {
                let from = (c * every).saturating_sub(win);
                let mut w: Vec<f32> = v[from..(c * every).max(from + 1).min(n)].to_vec();
                w.sort_by(|x, y| x.total_cmp(y));
                w[w.len() / 2].max(1e-7)
            })
            .collect()
    };
    let (mid_med, side_med) = (medians(&mid), medians(&side));
    // The level before block `i` (ending 100 ms before it) and after block `e`.
    let before = |m: &[f32], i: usize| m[(i.saturating_sub(20)) / every];
    let after = |m: &[f32], e: usize| m[((e + 20 + win) / every).min(m.len() - 1)];
    let db = |x: f32| 20.0 * x.max(1e-9).log10();
    let max_len = (THUMP_MAX_LEN / THUMP_BLOCK).round() as usize;
    let debug = std::env::var_os("VINYL_SLICER_DEBUG_SKIPS").is_some();
    let mut out = Vec::new();
    // Not in the first and last 2 s: the needle set down and lifted off.
    let edge = (2.0 / THUMP_BLOCK) as usize;
    let mut i = (win + 20).max(edge);
    while i + (win + 40).max(edge) < n {
        let base = before(&mid_med, i);
        if mid[i] <= 4.0 * base {
            i += 1;
            continue;
        }
        let mut e = i;
        while e < n && mid[e] > 2.0 * base {
            e += 1;
        }
        let pk = (i..e).max_by(|x, y| mid[*x].total_cmp(&mid[*y])).unwrap_or(i);
        let rise = db(mid[pk]) - db(base);
        let side_rise = db(side[pk]) - db(before(&side_med, i));
        // The music goes on at the level it had (no new, louder passage starts here).
        let steady = after(&mid_med, e) <= 3.0 * base;
        let mono = ch < 2 || rise - side_rise >= THUMP_MONO_DB;
        if debug && rise >= THUMP_MIN_DB - 6.0 {
            eprintln!(
                "debug thump? {:.3} s {} ms rise {rise:.1} dB side {side_rise:.1} dB steady {steady}",
                (i * b) as f64 / rate,
                (e - i) * 5
            );
        }
        if e - i <= max_len && rise >= THUMP_MIN_DB && steady && mono {
            let start = ((i * b) as f64 / rate - 0.005).max(0.0);
            let end = (e * b) as f64 / rate + 0.005;
            out.push(Fault { start, end, kind: Kind::Thump { db: rise }, remove: false, xfade_ms: DEFAULT_XFADE_MS, score: 0.0 });
        }
        i = e + 1;
    }
    out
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

    // Check every candidate at the full rate; keep (time s, lag frames, similarity,
    // treble similarity).
    let win = (0.3 * rate) as usize;
    let mut hits: Vec<(f64, usize, f32, f32)> = Vec::new();
    for (k, c) in cands.iter().enumerate() {
        progress(0.8 + 0.15 * k as f32 / cands.len().max(1) as f32);
        let at = ((c.at as f64 / cr) * rate) as usize + (0.1 * rate) as usize;
        let lag_est = ((c.lag as f64 / cr) * rate).round() as usize;
        if let Some((lag, s, treble)) = refine_drift(a, at, win, lag_est, (2.5 * d as f64) as usize + 2) {
            if s >= FINE_MIN && plausible_lag(lag as f64 / rate) {
                hits.push((at as f64 / rate, lag, s, treble));
            }
        }
    }

    // Matches close in time with (almost) the same lag belong to one skip.
    hits.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut groups: Vec<Vec<(f64, usize, f32, f32)>> = Vec::new();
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

    let debug = std::env::var_os("VINYL_SLICER_DEBUG_SKIPS").is_some();
    let mut out: Vec<Fault> = Vec::new();
    for g in groups {
        let best = g.iter().copied().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        let score = best.2;
        let lag = best.1;
        let lag_s = lag as f64 / rate;
        // Already inside the repetition found before (a groove that played many times).
        if out.last().is_some_and(|p| g[0].0 < p.end + lag_s * 0.5) {
            continue;
        }
        let treble = best.3;
        if debug {
            eprintln!("debug skip at {:.2} s lag {:.4} s score {:.2} treble {:.2} probes {}", best.0, lag_s, score, treble, g.len());
        }
        // One weak match is not enough; a strong one is. The noise must repeat too.
        if (g.len() < 2 && score < 0.75) || treble < TREBLE_MIN {
            continue;
        }
        // The whole repetition: from the first jump back to where the needle finally
        // went on, however many times the groove played.
        let r0 = follow(a, (g[0].0 * rate) as usize, g[0].1, false);
        let r1 = follow(a, (g.last().unwrap().0 * rate) as usize, g.last().unwrap().1, true);
        if debug {
            eprintln!("debug   repeats from {:.3} s to {:.3} s", r0 as f64 / rate, r1 as f64 / rate);
        }
        if let Some(f) = cut_repeat(a, r0, r1, lag, score) {
            out.push(f);
        }
    }
    progress(1.0);
    out
}

/// A window of the follow walk and its step (seconds).
const FOLLOW_WIN: f64 = 0.05;
const FOLLOW_STEP: f64 = 0.025;
/// Similarity a follow window needs, and how long it may stay below (seconds), e.g.
/// over a quiet bit.
const FOLLOW_MIN: f32 = 0.45;
const FOLLOW_GAP: f64 = 0.15;

/// Walks from `from` (frames) backwards or forwards as long as the audio is a copy of
/// the audio one turn before. The turn is not quite constant – wow and an off-centre
/// hole stretch and squeeze it by a few tenths of a millisecond – so the lag is
/// followed window by window. Returns the earliest (or the end of the latest) window
/// that still matched.
fn follow(a: &AudioData, from: usize, lag: usize, forward: bool) -> usize {
    let rate = a.rate as f64;
    let len = (FOLLOW_WIN * rate) as usize;
    let step = (FOLLOW_STEP * rate) as usize;
    let radius = ((0.0003 * rate) as usize).max(2);
    let max_miss = (FOLLOW_GAP / FOLLOW_STEP).round() as usize;
    let frames = a.frames();
    let (mut t, mut cur, mut last, mut misses) = (from, lag, from, 0);
    loop {
        if forward {
            if t + step + len >= frames {
                break;
            }
            t += step;
        } else {
            if t < cur + radius + step {
                break;
            }
            t -= step;
        }
        match refine(a, t, len, cur, radius) {
            Some((l, s)) if s >= FOLLOW_MIN => {
                cur = l;
                last = t;
                misses = 0;
            }
            _ => {
                misses += 1;
                if misses > max_miss {
                    break;
                }
            }
        }
    }
    if forward { last + len } else { last }
}

/// The fault for a repetition from `r0` to `r1` (frames; the audio there repeats the
/// audio one `lag` before). It leaves out whole turns and joins two points that carry
/// the same groove, found to the sample, so the side plays on as if the needle had
/// never jumped. It starts before the first jump, so the clicks of the jumps go too.
fn cut_repeat(a: &AudioData, r0: usize, r1: usize, lag: usize, score: f32) -> Option<Fault> {
    let rate = a.rate as f64;
    let span = (r1 - r0) as f64 / lag as f64;
    // The groove played `n` extra times; the measured span is a little fuzzy at its ends.
    let mut n = (span - 0.25).ceil().max(1.0) as usize;
    while n > 1 && r1 < (n - 1) * lag + r0 + (0.1 * rate) as usize {
        n -= 1;
    }
    // A join point `p` works when p + n turns still lies in the repetition, and p lies
    // at most one turn before it.
    let lo = r0.saturating_sub(lag);
    let hi = (r1.saturating_sub(n * lag)).min(r0).saturating_sub((0.02 * rate) as usize).max(lo);
    let step = (0.05 * rate) as usize;
    let mut tries: Vec<(usize, usize, f32)> = Vec::new();
    let mut p = hi;
    loop {
        if let Some((d, s)) = fit_join_frames(a, p, n * lag, n) {
            tries.push((p, d, s));
        }
        if p < lo + step {
            break;
        }
        p -= step;
    }
    let best = tries.iter().map(|t| t.2).fold(f32::MIN, f32::max);
    // The latest good point: just before the jump, so the least of the turn is joined.
    let (p, d, s) = *tries.iter().find(|t| t.2 >= best - 0.05)?;
    if std::env::var_os("VINYL_SLICER_DEBUG_SKIPS").is_some() {
        eprintln!("debug   {n} turns, join {:.4} s -> {:.4} s, alike {s:.2} (best {best:.2}, {} tried)", p as f64 / rate, (p + d) as f64 / rate, tries.len());
    }
    if s < 0.5 {
        return None;
    }
    let start = p as f64 / rate;
    let len = d as f64 / rate;
    Some(Fault { start, end: start + len, kind: Kind::Repeat { lag: len / n as f64 }, remove: true, xfade_ms: DEFAULT_XFADE_MS, score })
}

/// The exact distance (frames) from `p` to the same groove `n` turns later, near
/// `approx`, and how alike the two are.
fn fit_join_frames(a: &AudioData, p: usize, approx: usize, n: usize) -> Option<(usize, f32)> {
    let rate = a.rate as f64;
    let len = (FOLLOW_WIN * rate) as usize;
    // Up to 2 ms of drift per turn.
    let radius = ((0.002 * rate) as usize * n.max(1)).min(approx / 4);
    // Compare windows centred on the join.
    let at = (p + approx).checked_sub(len / 2)?;
    refine(a, at, len, approx, radius)
}

/// For a skip whose start was moved by hand: the end (seconds) that joins the same
/// groove again `n` turns of `lag` later, exact to the sample, or `None` when the
/// audio there does not match.
pub fn fit_join(a: &AudioData, start: f64, lag: f64, n: usize) -> Option<f64> {
    let rate = a.rate as f64;
    let p = (start * rate).round() as usize;
    let (d, s) = fit_join_frames(a, p, (n as f64 * lag * rate).round() as usize, n)?;
    (s >= 0.5).then(|| start + d as f64 / rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_made_to_fit_leaves_out_the_same_audio() {
        let mut seed = 0x2545_f491u32;
        let mut below = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % n
        };
        let spans = |list: &[Fault]| removals(list, 100, 10_000).iter().map(|r| (r.start, r.end)).collect::<Vec<_>>();
        for _ in 0..2000 {
            let list: Vec<Fault> = (0..6)
                .map(|_| {
                    let start = f64::from(below(12_000)) / 100.0 - 5.0;
                    Fault { remove: below(3) > 0, ..Fault::manual(start, start + f64::from(below(3000)) / 100.0) }
                })
                .collect();
            let (fitted, missing) = fit(list.clone(), 100.0);
            assert_eq!(spans(&fitted), spans(&list), "{list:?}");
            assert_eq!(fitted.len() + missing, list.len());
            assert!(fitted.iter().all(|f| f.start >= 0.0 && f.start < f.end && f.end <= 100.0), "{fitted:?}");
            assert!(fitted.windows(2).all(|w| w[0].end <= w[1].start), "{fitted:?}");
        }
    }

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

    /// A groove that plays five times on a turntable with a little wow (the turn is not
    /// quite constant), like the skip in the person's test side: one fault, four whole
    /// turns long, starting before the first jump and joining the same groove again.
    #[test]
    fn a_groove_that_plays_many_times_with_wow_is_one_fault_of_whole_turns() {
        let (src, _) = music(None);
        let rate = src.rate as f64;
        let ch = 2;
        let frames = src.frames();
        let (lag, jump, extra) = (1.8 * rate, 20.0 * rate, 4);
        let mut out = Vec::with_capacity(src.samples.len() + 2 * (extra * lag as usize));
        let (mut g, mut jumps, mut t) = (0f64, 0, 0f64);
        let mut jump_times = Vec::new();
        // Windowed-sinc reading (Lanczos, 16 taps), like a real capture of the groove.
        const TAPS: i64 = 8;
        let lanczos = |x: f64| {
            if x.abs() < 1e-9 {
                1.0
            } else {
                let px = std::f64::consts::PI * x;
                TAPS as f64 * px.sin() * (px / TAPS as f64).sin() / (px * px)
            }
        };
        while (g as usize) + (TAPS as usize) < frames {
            let i = g.floor() as i64;
            let k = g - i as f64;
            let mut acc = [0f64; 2];
            for j in (1 - TAPS)..=TAPS {
                let w = lanczos(j as f64 - k);
                let f = (i + j).max(0) as usize;
                for (c, v) in acc.iter_mut().enumerate() {
                    *v += src.samples[f * ch + c] as f64 * w;
                }
            }
            out.extend(acc.iter().map(|v| *v as f32));
            // Belt wow: ±0.05 % at 1.8 Hz, unrelated to the turn.
            g += 1.0 + 0.0005 * (t / rate * 1.8 * std::f64::consts::TAU).sin();
            t += 1.0;
            if jumps < extra && g >= jump {
                g -= lag;
                jumps += 1;
                jump_times.push(t / rate);
            }
        }
        let a = AudioData { rate: src.rate, channels: 2, bits: 16, samples: std::sync::Arc::new(out), name: "wow".into(), path: None };
        let found = find_repeats(&a, &|_| {});
        assert_eq!(found.len(), 1, "{found:?}");
        let f = &found[0];
        let turn = f.lag().unwrap();
        assert!((turn - 1.8).abs() < 0.003, "turn {turn}");
        assert!(((f.len() / turn) - 4.0).abs() < 1e-6, "four whole turns: {f:?}");
        assert!((f.len() - 7.2).abs() < 0.01, "{f:?}");
        assert!(f.start <= jump_times[0] && f.start >= jump_times[0] - 1.8, "starts before the first jump: {f:?} {jump_times:?}");
        assert!(f.end >= *jump_times.last().unwrap(), "ends after the last jump: {f:?} {jump_times:?}");
        // The two sides of the join carry the same groove.
        let end = fit_join(&a, f.start, turn, 4).expect("the join matches");
        assert!((end - f.end).abs() < 0.0002, "{end} vs {}", f.end);
    }

    /// The demo side repeats its music sample-exact (a loop, not a skip): no fault.
    #[test]
    fn the_looped_demo_music_is_no_skip() {
        let found = find_faults(&crate::audio::demo(), &|_| {});
        assert!(found.is_empty(), "{found:?}");
    }

    /// Adds a decaying low tone to both channels at `at` seconds: a hard first stroke
    /// down, then ringing at `hz`, dying away with time constant `decay` seconds.
    fn add_knock(a: &mut AudioData, at: f64, hz: f64, decay: f64, amp: f32) {
        let rate = a.rate as f64;
        let s = std::sync::Arc::make_mut(&mut a.samples);
        let i0 = (at * rate) as usize;
        for k in 0..(decay * 8.0 * rate) as usize {
            let t = k as f64 / rate;
            let v = -amp * ((-t / decay).exp() * (std::f64::consts::TAU * hz * t + std::f64::consts::FRAC_PI_2).sin()) as f32;
            s[(i0 + k) * 2] += v;
            s[(i0 + k) * 2 + 1] += v;
        }
    }

    #[test]
    fn a_needle_knock_is_found_as_a_thump_but_a_bass_drum_is_not() {
        let (clean, _) = music(None);
        assert!(find_thumps(&clean).is_empty());
        // The needle lands: 95 Hz, gone within about 25 ms.
        let mut knocked = music(None).0;
        add_knock(&mut knocked, 30.0, 95.0, 0.006, 3.0);
        let t = find_thumps(&knocked);
        assert_eq!(t.len(), 1, "{t:?}");
        assert!(t[0].start <= 30.0 && t[0].end >= 30.02 && t[0].len() < 0.06, "{t:?}");
        assert!(matches!(t[0].kind, Kind::Thump { db } if db >= THUMP_MIN_DB));
        assert!(!t[0].remove, "a thump is only marked; the person decides");
        // A bass drum of the same strength rings for a tenth of a second and more.
        let mut drum = music(None).0;
        add_knock(&mut drum, 30.0, 55.0, 0.06, 3.0);
        assert!(find_thumps(&drum).is_empty(), "{:?}", find_thumps(&drum));
        // A knock that sounds in one channel only (vertical) is no lateral needle knock.
        let mut one = music(None).0;
        {
            let s = std::sync::Arc::make_mut(&mut one.samples);
            let i0 = 30 * 44_100;
            for k in 0..2000 {
                let t = k as f64 / 44_100.0;
                s[(i0 + k) * 2] -= 3.0 * ((-t / 0.006).exp() * (std::f64::consts::TAU * 95.0 * t + 1.5708).sin()) as f32;
            }
        }
        assert!(find_thumps(&one).is_empty());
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

    /// Diagnostic: VINYL_SLICER_PROBE=<file>;<from s>;<to s>;<lag s>[;<window s>] prints
    /// the similarity with the audio about one lag before (lag followed to ±4 ms).
    #[test]
    #[ignore]
    fn probe_profile() {
        let Some(spec) = std::env::var_os("VINYL_SLICER_PROBE") else { return };
        let spec = spec.to_string_lossy().into_owned();
        let p: Vec<&str> = spec.split(';').collect();
        let a = crate::audio::load(std::path::Path::new(p[0])).unwrap();
        let rate = a.rate as f64;
        let (from, to, lag) = (p[1].parse::<f64>().unwrap(), p[2].parse::<f64>().unwrap(), p[3].parse::<f64>().unwrap());
        let lagf = (lag * rate).round() as usize;
        let stepw = p.get(4).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.05);
        let len = (stepw * rate) as usize;
        let mut t = from;
        while t < to {
            let at = (t * rate) as usize;
            let (bl, w) = refine(&a, at, len, lagf, (0.004 * rate) as usize).unwrap_or((lagf, 0.0));
            let tr = sim(&a, at, bl, len, 3);
            print!("lag {:.5} ", bl as f64 / rate);
            let x = seg(&a, at, len, 0);
            let rms = (x.iter().map(|v| v * v).sum::<f32>() / len as f32).sqrt();
            let d = seg(&a, at, len, 1);
            let peak = d.iter().fold(0f32, |m, v| m.max(v.abs()));
            println!("{:>8.3} wh {:>5.2} tr {:>5.2} rms {:.4} dpk {:.4}", t, w, tr, rms, peak);
            t += stepw;
        }
    }

    /// Diagnostic: VINYL_SLICER_SHAPE=<file>;<at s> prints the mid channel around `at`
    /// in 1 ms averages, and its spectrum split into bands, for 40 ms before to 120 ms after.
    #[test]
    #[ignore]
    fn print_shape() {
        let Some(spec) = std::env::var_os("VINYL_SLICER_SHAPE") else { return };
        let spec = spec.to_string_lossy().into_owned();
        let p: Vec<&str> = spec.split(';').collect();
        let a = crate::audio::load(std::path::Path::new(p[0])).unwrap();
        let rate = a.rate as f64;
        let at = (p[1].parse::<f64>().unwrap() * rate) as usize;
        let ch = a.channels;
        let ms = (rate / 1000.0) as usize;
        let mid = |f: usize| a.samples[f * ch..f * ch + ch].iter().sum::<f32>() / ch as f32;
        let mut line = String::new();
        for k in 0..160 {
            let f0 = at - 40 * ms + k * ms;
            let v: f32 = (f0..f0 + ms).map(mid).sum::<f32>() / ms as f32;
            line.push_str(&format!("{:+.2} ", v));
            if k % 20 == 19 {
                println!("{:>5} ms: {line}", k as i64 - 59);
                line.clear();
            }
        }
    }

    /// Diagnostic: VINYL_SLICER_BURSTS=<file>[;<file>…] lists short low-frequency bursts
    /// with their level in the mid (L+R) and side (L−R) channel.
    #[test]
    #[ignore]
    fn scan_bursts() {
        let Some(spec) = std::env::var_os("VINYL_SLICER_BURSTS") else { return };
        for path in spec.to_string_lossy().split(';') {
            let a = crate::audio::load(std::path::Path::new(path)).unwrap();
            if a.channels < 2 {
                continue;
            }
            let rate = a.rate as f64;
            let b = (0.005 * rate) as usize;
            let n = a.frames() / b;
            let k = (-std::f64::consts::TAU * 150.0 / rate).exp() as f32;
            let (mut m1, mut m2, mut s1, mut s2) = (0f32, 0f32, 0f32, 0f32);
            let (mut lm, mut ls, mut hs) = (vec![0f32; n], vec![0f32; n], vec![0f32; n]);
            let mut prev_s = 0f32;
            for blk in 0..n {
                let (mut em, mut es, mut eh) = (0f64, 0f64, 0f64);
                for f in blk * b..(blk + 1) * b {
                    let (l, r) = (a.samples[f * 2], a.samples[f * 2 + 1]);
                    let (m, s) = ((l + r) * 0.5, (l - r) * 0.5);
                    m1 = k * m1 + (1.0 - k) * m;
                    m2 = k * m2 + (1.0 - k) * m1;
                    s1 = k * s1 + (1.0 - k) * s;
                    s2 = k * s2 + (1.0 - k) * s1;
                    em += (m2 * m2) as f64;
                    es += (s2 * s2) as f64;
                    eh += ((s - prev_s) * (s - prev_s)) as f64;
                    prev_s = s;
                }
                lm[blk] = (em / b as f64).sqrt() as f32;
                ls[blk] = (es / b as f64).sqrt() as f32;
                hs[blk] = (eh / b as f64).sqrt() as f32;
            }
            let med = |v: &[f32], from: usize, to: usize| {
                let mut w: Vec<f32> = v[from..to].to_vec();
                w.sort_by(|x, y| x.total_cmp(y));
                w[w.len() / 2].max(1e-7)
            };
            let db = |x: f32| 20.0 * x.max(1e-9).log10();
            let mut rows = Vec::new();
            let mut i = 120;
            while i + 40 < n {
                let tot = |j: usize| lm[j] + ls[j];
                let base: Vec<f32> = (i - 120..i - 20).map(tot).collect();
                let mut bs = base.clone();
                bs.sort_by(|x, y| x.total_cmp(y));
                let bt = bs[bs.len() / 2].max(1e-7);
                if tot(i) > 4.0 * bt {
                    let mut e = i;
                    while e < n && tot(e) > 2.0 * bt {
                        e += 1;
                    }
                    let pk = (i..e).max_by(|x, y| tot(*x).total_cmp(&tot(*y))).unwrap();
                    let side_rise = db(ls[pk]) - db(med(&ls, i - 120, i - 20));
                    let mid_rise = db(lm[pk]) - db(med(&lm, i - 120, i - 20));
                    let side_vs_mid = db(ls[pk]) - db(lm[pk]);
                    let base_svm = db(med(&ls, i - 120, i - 20)) - db(med(&lm, i - 120, i - 20));
                    let hf = (pk.saturating_sub(20)..pk + 2).map(|j| hs[j]).fold(0f32, f32::max) / med(&hs, i - 120, i - 20);
                    rows.push((side_vs_mid - base_svm, pk as f64 * b as f64 / rate, (e - i) as f64 * b as f64 / rate, mid_rise, side_rise, side_vs_mid, base_svm, hf));
                    i = e + 1;
                } else {
                    i += 1;
                }
            }
            if std::env::var_os("VINYL_SLICER_BY_MID").is_some() { rows.sort_by(|x, y| y.3.total_cmp(&x.3)); } else { rows.sort_by(|x, y| y.0.total_cmp(&x.0)); }
            println!("== {} bursts in {path}", rows.len());
            let near: Option<f64> = std::env::var("VINYL_SLICER_NEAR").ok().and_then(|v| v.parse().ok());
            for r in rows.iter().filter(|r| near.is_none_or(|t| (r.1 - t).abs() < 1.0)).take(std::env::var("VINYL_SLICER_TAKE").ok().and_then(|v| v.parse().ok()).unwrap_or(8)) {
                println!(
                    "  {:>9.3} s {:>3.0} ms  mid +{:>4.1} dB side +{:>4.1} dB  side-mid {:>5.1} dB (base {:>5.1})  side-HF {:>5.1}x  => {:>5.1}",
                    r.1, r.2 * 1000.0, r.3, r.4, r.5, r.6, r.7, r.0
                );
            }
        }
    }

    /// Diagnostic: VINYL_SLICER_SCAN=<file>;<from s>;<to s> prints, every 100 ms, the
    /// best lag (0.3–12 s) and its similarity on a whitened 2 kHz copy.
    #[test]
    #[ignore]
    fn scan_lags() {
        let Some(spec) = std::env::var_os("VINYL_SLICER_SCAN") else { return };
        let spec = spec.to_string_lossy().into_owned();
        let p: Vec<&str> = spec.split(';').collect();
        let a = crate::audio::load(std::path::Path::new(p[0])).unwrap();
        let (from, to) = (p[1].parse::<f64>().unwrap(), p[2].parse::<f64>().unwrap());
        let ch = a.channels;
        let d = (a.rate as usize / 2000).max(1);
        let cr = a.rate as f64 / d as f64;
        let s0 = ((from - 13.0).max(0.0) * a.rate as f64) as usize;
        let s1 = ((to + 1.0) * a.rate as f64) as usize;
        let x: Vec<f32> = a.samples[s0 * ch..(s1 * ch).min(a.samples.len())].chunks(d * ch).map(|b| b.iter().sum::<f32>() / b.len() as f32).collect();
        let x = whiten(&x);
        let w = (0.25 * cr) as usize;
        let base = s0 as f64 / a.rate as f64;
        let mut t = from;
        while t < to {
            let i = ((t - base) * cr) as usize;
            let mut best = (0usize, -1f32);
            let mut second = (0usize, -1f32);
            for l in (0.3 * cr) as usize..(12.0 * cr) as usize {
                if l > i {
                    break;
                }
                let s = ncc(&x[i..i + w], &x[i - l..i - l + w]);
                if s > best.1 {
                    if (l as i64 - best.0 as i64).abs() > (0.05 * cr) as i64 {
                        second = best;
                    }
                    best = (l, s);
                } else if s > second.1 && (l as i64 - best.0 as i64).abs() > (0.05 * cr) as i64 {
                    second = (l, s);
                }
            }
            println!("{:>8.2} lag {:>7.3} sim {:>5.2} | 2nd {:>7.3} {:>5.2}", t, best.0 as f64 / cr, best.1, second.0 as f64 / cr, second.1);
            t += 0.1;
        }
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
        let r = [Removal { start: 400, end: 600, xfade: 0, power: false }];
        let out = render(&s, 1, 0, 1000, &r);
        assert_eq!(out.len(), 800);
        assert_eq!(out[399], 399.0);
        assert_eq!(out[400], 600.0);
        let r = [Removal { start: 400, end: 600, xfade: 20, power: false }];
        let out = render(&s, 1, 0, 1000, &r);
        assert_eq!(out.len(), 800);
        assert_eq!(out[389], 389.0);
        assert_eq!(out[410], 610.0);
        // A slice that begins inside a removed part starts after it.
        let out = render(&s, 1, 500, 700, &[Removal { start: 400, end: 600, xfade: 0, power: false }]);
        assert_eq!(out[0], 600.0);
        assert_eq!(out.len(), 100);
    }

    #[test]
    fn the_list_survives_a_round_trip_and_reads_plain_rx_regions() {
        let f = vec![
            Fault { start: 83.4567, end: 85.2597, kind: Kind::Repeat { lag: 1.80300 }, remove: true, xfade_ms: 10.0, score: 0.94 },
            Fault { start: 120.0, end: 120.25, kind: Kind::Manual, remove: false, xfade_ms: 0.0, score: 0.0 },
            Fault { start: 130.0, end: 130.04, kind: Kind::Thump { db: 24.5 }, remove: false, xfade_ms: 10.0, score: 0.0 },
        ];
        let back = parse_list(&list_text(&f)).unwrap();
        assert_eq!(back.len(), 3);
        assert_eq!(back[2].kind, Kind::Thump { db: 24.5 });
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
