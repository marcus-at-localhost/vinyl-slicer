//! Writing slices (FLAC/WAV), the iZotope RX marker list and a CUE sheet.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::audio::AudioData;
use crate::faults::Removal;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Flac,
    Wav,
    /// The source's own format, cut without re-encoding (needs ffmpeg).
    Copy,
}

impl Format {
    /// File extension of the slices; `Copy` keeps the source's extension.
    pub fn ext(self, source: Option<&Path>) -> String {
        match self {
            Format::Flac => "flac".into(),
            Format::Wav => "wav".into(),
            Format::Copy => source
                .and_then(|p| p.extension())
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_else(|| "wav".into()),
        }
    }
}

pub struct Slice {
    pub start: f64,
    pub end: f64,
    pub title: String,
}

/// Windows-safe file name part.
pub fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() { "Track".into() } else { s }
}

pub fn slice_file_name(nr: usize, title: &str, ext: &str) -> String {
    format!("{:02} - {}.{}", nr, sanitize(title), ext)
}

/// File name of slice `i` (0-based): from its Discogs tags ("NN - Artist - Title") when
/// it has some, else "NN - Title".
pub fn named_slice(i: usize, slice: &Slice, tags: Option<&crate::discogs::Tags>, ext: &str) -> String {
    match tags {
        Some(t) => crate::discogs::track_filename(t, ext),
        None => slice_file_name(i + 1, &slice.title, ext),
    }
}

/// The slice as integer samples, with the faults in `removals` left out and short
/// fades at both ends. Without removals the samples are the source's own.
fn to_ints(a: &AudioData, start: f64, end: f64, bits: u32, fade_s: f64, removals: &[Removal]) -> Vec<i32> {
    let ch = a.channels;
    let f0 = ((start * a.rate as f64).round() as usize).min(a.frames());
    let f1 = ((end * a.rate as f64).round() as usize).clamp(f0, a.frames());
    let kept;
    let (src, f0, n) = if removals.iter().any(|r| r.end > f0 && r.start < f1) {
        kept = crate::faults::render(&a.samples, ch, f0, f1, removals);
        (kept.as_slice(), 0, kept.len() / ch)
    } else {
        (&a.samples[..], f0, f1 - f0)
    };
    let fade = ((fade_s * a.rate as f64) as usize).min(n / 2);
    let scale = (1i64 << (bits - 1)) as f32;
    let max = (1i64 << (bits - 1)) as f32 - 1.0;
    let mut out = Vec::with_capacity(n * ch);
    for i in 0..n {
        let g = if fade > 0 && i < fade {
            i as f32 / fade as f32
        } else if fade > 0 && n - 1 - i < fade {
            (n - 1 - i) as f32 / fade as f32
        } else {
            1.0
        };
        for c in 0..ch {
            let v = src[(f0 + i) * ch + c] * g * scale;
            out.push(v.round().clamp(-scale, max) as i32);
        }
    }
    out
}

fn vorbis_comment(tags: &[(&str, String)]) -> Vec<u8> {
    let mut b = Vec::new();
    let vendor = b"vinyl-slicer";
    b.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    b.extend_from_slice(vendor);
    b.extend_from_slice(&(tags.len() as u32).to_le_bytes());
    for (k, v) in tags {
        let entry = format!("{k}={v}");
        b.extend_from_slice(&(entry.len() as u32).to_le_bytes());
        b.extend_from_slice(entry.as_bytes());
    }
    b
}

/// Why a track file was not written.
#[derive(Debug, PartialEq)]
pub enum Stop {
    Canceled,
    Failed(String),
}

fn failed(e: impl std::fmt::Display) -> Stop {
    Stop::Failed(e.to_string())
}

/// Writes the file of one track, whole or not at all.
#[allow(clippy::too_many_arguments)]
pub fn write_slice(
    a: &AudioData,
    slice: &Slice,
    nr: usize,
    total: usize,
    fmt: Format,
    fade_s: f64,
    tags: Option<&crate::discogs::Tags>,
    path: &Path,
    removals: &[Removal],
) -> Result<(), String> {
    let never = AtomicBool::new(false);
    write_track(a, slice, nr, total, fmt, fade_s, tags, path, removals, None, &never).map_err(|e| match e {
        Stop::Failed(e) => e,
        // Nothing cancels it.
        Stop::Canceled => "Canceled".into(),
    })
}

/// `write_slice` that stops when `cancel` is set, also within a long track. The track is
/// written to a file of its own beside `path` and renamed over it once it is complete, so
/// a file that is there stays whole until then. `ffmpeg` is the program that cuts
/// `Format::Copy`; without one it is looked for.
#[allow(clippy::too_many_arguments)]
pub fn write_track(
    a: &AudioData,
    slice: &Slice,
    nr: usize,
    total: usize,
    fmt: Format,
    fade_s: f64,
    tags: Option<&crate::discogs::Tags>,
    path: &Path,
    removals: &[Removal],
    ffmpeg: Option<&Path>,
    cancel: &AtomicBool,
) -> Result<(), Stop> {
    let canceled = || if cancel.load(Ordering::Relaxed) { Err(Stop::Canceled) } else { Ok(()) };
    canceled()?;
    // The extension stays the last one: ffmpeg picks the container by it.
    let suffix = path.extension().map(|e| format!("tmp.{}", e.to_string_lossy())).unwrap_or_else(|| "tmp".into());
    if fmt == Format::Copy {
        let src = a.path.as_deref().ok_or_else(|| failed("Cutting without re-encoding needs an audio file (not the demo side)"))?;
        if same_file(src, path) {
            return Err(failed("This file is the side itself"));
        }
        let exe = match ffmpeg {
            Some(exe) => exe.to_path_buf(),
            None => crate::ffmpeg::find().ok_or_else(|| failed("Cutting without re-encoding needs ffmpeg, which was not found"))?,
        };
        return whole_file(path, &suffix, failed, |temp| {
            let done = crate::ffmpeg::copy_slice(&exe, src, slice.start, slice.end, &slice.title, tags, temp, cancel).map_err(Stop::Failed)?;
            if done { canceled() } else { Err(Stop::Canceled) }
        });
    }
    let bits = a.export_bits();
    let ints = to_ints(a, slice.start, slice.end, bits, fade_s, removals);
    whole_file(path, &suffix, failed, |temp| {
        match fmt {
            Format::Copy => unreachable!(),
            Format::Wav => {
                let spec = hound::WavSpec {
                    channels: a.channels as u16,
                    sample_rate: a.rate,
                    bits_per_sample: bits as u16,
                    sample_format: hound::SampleFormat::Int,
                };
                let mut w = hound::WavWriter::create(temp, spec).map_err(failed)?;
                for chunk in ints.chunks(1 << 16) {
                    canceled()?;
                    for &v in chunk {
                        w.write_sample(v).map_err(failed)?;
                    }
                }
                w.finalize().map_err(failed)?;
            }
            Format::Flac => {
                use flacenc::component::BitRepr;
                use flacenc::error::Verify;
                let config = flacenc::config::Encoder::default()
                    .into_verified()
                    .map_err(|e| failed(format!("{e:?}")))?;
                let source = Stoppable {
                    source: flacenc::source::MemSource::from_samples(&ints, a.channels, bits as usize, a.rate as usize),
                    cancel,
                };
                let mut stream =
                    flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
                        .map_err(|e| failed(format!("Can't encode FLAC: {e:?}")))?;
                // What the encoder got is only a part of the track.
                canceled()?;
                // The encoder counts the short last block as the smallest one. FLAC does not:
                // different sizes mean blocks of variable size, and strict readers then
                // refuse the file.
                let block = stream.stream_info().max_block_size();
                stream.stream_info_mut().set_block_sizes(block, block).map_err(|e| failed(format!("{e:?}")))?;
                let tags = match tags {
                    // Discogs tags: multi-values become repeated fields.
                    Some(t) => {
                        let flat: Vec<(&str, String)> =
                            t.iter().flat_map(|(k, vs)| vs.iter().map(move |v| (k.as_str(), v.clone()))).collect();
                        vorbis_comment(&flat)
                    }
                    None => vorbis_comment(&[
                        ("TITLE", slice.title.clone()),
                        ("TRACKNUMBER", nr.to_string()),
                        ("TRACKTOTAL", total.to_string()),
                    ]),
                };
                if let Ok(block) = flacenc::component::MetadataBlockData::new_unknown(4, &tags) {
                    stream.add_metadata_block(block);
                }
                let mut sink = flacenc::bitsink::ByteSink::new();
                stream.write(&mut sink).map_err(|e| failed(format!("{e:?}")))?;
                std::fs::write(temp, sink.as_slice()).map_err(failed)?;
            }
        }
        canceled()
    })
}

/// The samples for the FLAC encoder, which end early when the export is canceled. (An
/// error would leave the threads of the encoder waiting for ever.)
struct Stoppable<'a> {
    source: flacenc::source::MemSource,
    cancel: &'a AtomicBool,
}

impl flacenc::source::Source for Stoppable<'_> {
    fn channels(&self) -> usize {
        self.source.channels()
    }
    fn bits_per_sample(&self) -> usize {
        self.source.bits_per_sample()
    }
    fn sample_rate(&self) -> usize {
        self.source.sample_rate()
    }
    fn read_samples<F: flacenc::source::Fill>(&mut self, block_size: usize, dest: &mut F) -> Result<usize, flacenc::error::SourceError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Ok(0);
        }
        self.source.read_samples(block_size, dest)
    }
    fn len_hint(&self) -> Option<usize> {
        self.source.len_hint()
    }
}

/// Whether both paths name one file that is there.
pub fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// An error that can say one thing more.
pub trait Also {
    fn also(self, note: String) -> Self;
}

impl Also for std::io::Error {
    fn also(self, note: String) -> Self {
        Self::new(self.kind(), format!("{self}; {note}"))
    }
}

impl Also for Stop {
    fn also(self, note: String) -> Self {
        Self::Failed(match self {
            Self::Failed(e) => format!("{e}; {note}"),
            // Nothing else went wrong, but this has to be seen.
            Self::Canceled => note,
        })
    }
}

/// Removes its file unless the file has taken its place, also when the writer panics.
struct Temp(Option<PathBuf>);

impl Drop for Temp {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Lets `write` fill a file of its own beside `path`, ending in `suffix`, and renames that
/// over `path`. A failure removes it again, so that there is neither half a file nor the
/// old one destroyed. `io` turns what the system says about the file into the error.
pub fn whole_file<E: Also>(
    path: &Path,
    suffix: &str,
    io: impl Fn(std::io::Error) -> E,
    write: impl FnOnce(&Path) -> Result<(), E>,
) -> Result<(), E> {
    // Into the file a link points to, so that the link stays.
    let linked = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink());
    let target: PathBuf = if linked { std::fs::canonicalize(path).map_err(&io)? } else { path.to_path_buf() };
    let dir = target.parent().unwrap_or(Path::new(""));
    let mut n = 0;
    let temp = loop {
        let temp = dir.join(format!("vinyl-slicer-{}-{n}.{suffix}", std::process::id()));
        match std::fs::File::create_new(&temp) {
            Ok(_) => break temp,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            Err(e) => return Err(io(e)),
        }
    };
    let mut guard = Temp(Some(temp.clone()));
    let done = write(&temp).and_then(|()| {
        // On the disk before it takes the place of anything.
        std::fs::File::options().write(true).open(&temp).and_then(|f| f.sync_all()).map_err(&io)?;
        std::fs::rename(&temp, &target).map_err(&io)
    });
    guard.0 = None;
    done.map_err(|e| match std::fs::remove_file(&temp) {
        Err(left) if left.kind() != std::io::ErrorKind::NotFound => {
            let name = temp.file_name().unwrap_or(temp.as_os_str()).to_string_lossy().into_owned();
            e.also(format!("{name} was not removed: {left}"))
        }
        _ => e,
    })
}

// ------------------------------------------------------------------ RX marker list

fn rx_time(t: f64) -> String {
    let units = (t.max(0.0) * 1e8).round() as u64;
    let secs = units / 100_000_000;
    let frac = units % 100_000_000;
    format!("{:02}:{:02}:{:02},{:08}", secs / 3600, (secs / 60) % 60, secs % 60, frac)
}

/// Marker list as iZotope RX exports it (regions, "Time" format).
pub fn rx_marker_text(regions: &[(f64, f64)]) -> String {
    let mut s = String::from("Marker file version: 1\r\nTime format: Time\r\n");
    for (i, (a, b)) in regions.iter().enumerate() {
        s.push_str(&format!("Region {}\t{}\t{}\t\r\n", i + 1, rx_time(*a), rx_time(*b)));
    }
    s
}

fn parse_rx_time(t: &str) -> Option<f64> {
    let t = t.trim();
    let (hms, frac) = match t.find([',', '.']) {
        Some(p) => (&t[..p], &t[p + 1..]),
        None => (t, ""),
    };
    let p: Vec<&str> = hms.split(':').collect();
    if p.len() != 3 {
        return None;
    }
    let mut h: i64 = p[0].parse().ok()?;
    let mut m: i64 = p[1].parse().ok()?;
    let s: i64 = p[2].parse().ok()?;
    // RX sometimes writes a time just below a full minute with the minute rounded up
    // and three second digits: "00:24:059,99" means 23:59.99.
    if p[2].len() == 3 && (m > 0 || h > 0) {
        if m == 0 {
            h -= 1;
            m = 59;
        } else {
            m -= 1;
        }
    }
    let f: f64 = if frac.is_empty() { 0.0 } else { format!("0.{frac}").parse().ok()? };
    Some((h * 3600 + m * 60 + s) as f64 + f)
}

/// Regions (start, end) in seconds from an RX marker export; single markers count as
/// regions of length zero.
pub fn parse_rx_markers(text: &str) -> Result<Vec<(f64, f64)>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines();
    if !lines.next().unwrap_or("").starts_with("Marker file version") {
        return Err("Not an RX marker list (first line missing)".into());
    }
    if !lines.next().unwrap_or("").contains("Time") {
        return Err("The marker list must be exported in the \"Time\" format".into());
    }
    let mut out = Vec::new();
    for line in lines {
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() < 2 || c[1].trim().is_empty() {
            continue;
        }
        let time = |t: &str| parse_rx_time(t).ok_or_else(|| format!("Can't read the time: {}", line.trim()));
        let a = time(c[1])?;
        // A marker without an end is a point.
        let b = match c.get(2).filter(|x| !x.trim().is_empty()) {
            Some(end) => time(end)?,
            None => a,
        };
        out.push((a, b));
    }
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    Ok(out)
}

// ------------------------------------------------------------------ CUE sheet

/// Seconds -> CD frames, rounded down (as vinylpipe reads RX marker times).
fn cd_frames(t: f64) -> u64 {
    (t.max(0.0) * 75.0 + 1e-6) as u64
}

fn cue_time(f: u64) -> String {
    format!("{:02}:{:02}:{:02}", f / 4500, (f % 4500) / 75, f % 75)
}

/// "<Artist> - <Album>" -> (artist, album); without " - " the whole name is the album.
pub fn split_name(base: &str) -> (String, String) {
    match base.split_once(" - ") {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (String::new(), base.to_string()),
    }
}

/// CUE sheet for the unsliced side: UTF-8 with BOM and CRLF,
/// INDEX 00 marks a pause before a track. With placeholder titles it is the
/// same text vinylpipe's `side` step builds from an RX marker list.
pub fn cue_text(file_name: &str, performer: &str, album: &str, slices: &[Slice]) -> String {
    let q = |s: &str| s.replace('"', "'");
    let mut out = Vec::new();
    if !performer.is_empty() {
        out.push(format!("PERFORMER \"{}\"", q(performer)));
    }
    out.push(format!("TITLE \"{}\"", q(album)));
    out.push(format!("FILE \"{}\" WAVE", file_name));
    let mut prev_end = 0;
    for (i, s) in slices.iter().enumerate() {
        let (start, end) = (cd_frames(s.start), cd_frames(s.end));
        out.push(format!("  TRACK {:02} AUDIO", i + 1));
        out.push(format!("    TITLE \"{}\"", q(&s.title)));
        if !performer.is_empty() {
            out.push(format!("    PERFORMER \"{}\"", q(performer)));
        }
        if start > prev_end {
            out.push(format!("    INDEX 00 {}", cue_time(prev_end)));
        }
        out.push(format!("    INDEX 01 {}", cue_time(start)));
        prev_end = end;
    }
    format!("\u{feff}{}\r\n", out.join("\r\n"))
}

/// What a CUE sheet says about a side.
pub struct CueCuts {
    /// Start and end of each track, in seconds. `None`: the sheet states no end.
    pub regions: Vec<(f64, Option<f64>)>,
    /// "Artist - Album", or the album alone. Empty when the sheet has no album title.
    pub album: String,
    /// One for each track, empty for a track without a title.
    pub titles: Vec<String>,
}

/// "MM:SS:FF" with 75 frames in a second -> seconds.
fn parse_cue_time(t: &str) -> Option<f64> {
    let p: Vec<u32> = t.trim().split(':').map(str::parse).collect::<Result<_, _>>().ok()?;
    let &[m, s, f] = p.as_slice() else { return None };
    Some(f64::from(m) * 60.0 + f64::from(s) + f64::from(f) / 75.0)
}

/// Reads a CUE sheet. A track starts at `INDEX 01` and ends at the `INDEX 00` of the next.
/// A sheet for more than one file gives no regions: its times do not fit one side.
/// A text without a `TRACK` line is not a CUE sheet, so it is an error.
pub fn parse_cue(text: &str) -> Result<CueCuts, String> {
    #[derive(Default)]
    struct Track {
        title: String,
        /// `INDEX 00`, where the track before this one ends.
        pause: Option<f64>,
        start: Option<f64>,
    }
    let unquoted = |v: &str| {
        let v = v.trim();
        v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v).to_string()
    };
    let (mut performer, mut album) = (String::new(), String::new());
    let mut tracks: Vec<Track> = Vec::new();
    let mut files = 0;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        let (command, value) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match command.to_ascii_uppercase().as_str() {
            "FILE" => files += 1,
            "TRACK" => tracks.push(Track::default()),
            "TITLE" => *tracks.last_mut().map_or(&mut album, |t| &mut t.title) = unquoted(value),
            "PERFORMER" if tracks.is_empty() => performer = unquoted(value),
            "INDEX" => {
                let Some(track) = tracks.last_mut() else { continue };
                let (number, time) = value.trim().split_once(char::is_whitespace).unwrap_or((value, ""));
                let index = match number.parse::<u32>() {
                    Ok(0) => &mut track.pause,
                    Ok(1) => &mut track.start,
                    _ => continue,
                };
                *index = Some(parse_cue_time(time).ok_or_else(|| format!("Can't read the time: {line}"))?);
            }
            _ => {}
        }
    }
    if tracks.is_empty() {
        return Err("Not a CUE sheet (no TRACK line)".into());
    }
    let mut regions = Vec::new();
    for (i, track) in tracks.iter().enumerate() {
        let start = track.start.ok_or_else(|| format!("Track {} has no INDEX 01", i + 1))?;
        regions.push((start, tracks.get(i + 1).and_then(|next| next.pause)));
    }
    if files > 1 {
        regions.clear();
    }
    if !performer.is_empty() && !album.is_empty() {
        album = format!("{performer} - {album}");
    }
    Ok(CueCuts { regions, album, titles: tracks.into_iter().map(|t| t.title).collect() })
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// LosslessCut project ("<name>-proj.llc"), which LosslessCut loads by itself when the
/// side is opened; it then exports the segments without re-encoding.
pub fn llc_text(file_name: &str, slices: &[Slice]) -> String {
    let mut s = format!("{{\n  \"version\": 1,\n  \"mediaFileName\": {},\n  \"cutSegments\": [\n", json_str(file_name));
    for (i, x) in slices.iter().enumerate() {
        s.push_str(&format!(
            "    {{ \"start\": {:.6}, \"end\": {:.6}, \"name\": {} }}{}\n",
            x.start,
            x.end,
            json_str(&x.title),
            if i + 1 < slices.len() { "," } else { "" }
        ));
    }
    s.push_str("  ]\n}\n");
    s
}

/// Files written beside the side: CUE, LosslessCut project, RX marker list, track names.
pub struct Sidecars {
    pub cue: std::path::PathBuf,
    pub llc: std::path::PathBuf,
    pub markers: std::path::PathBuf,
    pub names: std::path::PathBuf,
}

#[derive(Clone, Copy)]
pub struct SidecarChoice {
    pub cue: bool,
    pub llc: bool,
    pub markers: bool,
}

/// The chosen cut lists beside the side and what goes into each: CUE, project, markers.
/// `name` is "<Artist> - <Album>".
pub fn sidecar_texts(audio: &Path, name: &str, slices: &[Slice], c: SidecarChoice) -> Vec<(std::path::PathBuf, String)> {
    let paths = sidecars(audio);
    let file = audio.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut texts = Vec::new();
    if c.cue {
        let (performer, album) = split_name(name);
        texts.push((paths.cue, cue_text(&file, &performer, &album, slices)));
    }
    if c.llc {
        texts.push((paths.llc, llc_text(&file, slices)));
    }
    if c.markers {
        texts.push((paths.markers, rx_marker_text(&slices.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>())));
    }
    texts
}

/// Fails when no file can be made in `dir`.
pub fn probe_folder(dir: &Path) -> std::io::Result<()> {
    let probe = dir.join(format!("vinyl-slicer-{}-probe.tmp", std::process::id()));
    std::fs::File::create(&probe)?;
    std::fs::remove_file(&probe)
}

/// Whether `name` is one that `whole_file` gives its temporary files, exactly; if so, the
/// process that made it.
fn temp_owner(name: &str) -> Option<u32> {
    let number = |t: &str| t.parse::<u32>().ok().filter(|n| n.to_string() == t);
    let (pid, rest) = name.strip_prefix("vinyl-slicer-")?.split_once('-')?;
    let (n, suffix) = rest.split_once('.')?;
    number(n).filter(|&n| n <= 100)?;
    let ext = |e: &str| !e.is_empty() && e.bytes().all(|b| b.is_ascii_alphanumeric());
    (suffix == "tmp" || suffix.strip_prefix("tmp.").is_some_and(ext)).then(|| number(pid)).flatten()
}

/// Removes what a killed run left in `dir`: its temporary files look like audio files.
/// Whether another process still runs is not asked, so only files that have not been
/// written for a day go, and never one of this process.
pub fn remove_stale_temps(dir: &Path, now: std::time::SystemTime) {
    const OLD: std::time::Duration = std::time::Duration::from_secs(24 * 3600);
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let owner = entry.file_name().to_str().and_then(temp_owner);
        if owner.is_none_or(|pid| pid == std::process::id()) {
            continue;
        }
        // Not through a link, and no folder.
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_file() && meta.modified().is_ok_and(|m| now.duration_since(m).is_ok_and(|age| age > OLD)) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Writes `data` to `path`, whole or not at all (see `whole_file`).
pub fn replace_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    whole_file(path, "tmp", |e| e, |temp| std::fs::write(temp, data))
}

/// Writes the chosen cut lists beside the side. `name` is "<Artist> - <Album>".
pub fn write_sidecars(audio: &Path, name: &str, slices: &[Slice], c: SidecarChoice) -> Result<Vec<std::path::PathBuf>, String> {
    let mut written = Vec::new();
    for (p, text) in sidecar_texts(audio, name, slices, c) {
        std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
        written.push(p);
    }
    Ok(written)
}

pub fn sidecars(audio: &Path) -> Sidecars {
    let stem = audio.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    Sidecars {
        cue: audio.with_extension("cue"),
        llc: audio.with_file_name(format!("{stem}-proj.llc")),
        markers: audio.with_extension("txt"),
        names: audio.with_file_name(format!("{stem}-tracks.txt")),
    }
}

/// First line of a names file whose numbered lines are to be taken as they are.
const EXACT: &str = "# Vinyl Slicer: exact titles";

/// Track names, one per line, from the list beside the side ("<name>-tracks.txt").
/// Empty lines and a UTF-8 BOM are ignored, numbering like "01" or "1." is dropped,
/// text after a tab counts as a comment (e.g. a time or the artist). After the line
/// `EXACT` nothing is dropped but each line's number: see `names_text`.
pub fn parse_track_names(text: &str) -> Vec<String> {
    let text = text.trim_start_matches('\u{feff}');
    if text.lines().next() == Some(EXACT) {
        let unnumbered = |l: &str| match l.split_once(' ') {
            Some((n, title)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => title.to_string(),
            _ => l.to_string(),
        };
        return text.lines().skip(1).map(unnumbered).collect();
    }
    text.lines()
        .map(|l| {
            let l = l.split('\t').next().unwrap_or("").trim();
            let l = l.strip_prefix('-').unwrap_or(l).trim();
            // "01 Title", "1. Title", "1) Title" -> title
            let no_num = match l.split_once(char::is_whitespace) {
                Some((first, rest)) if first.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ')') && first.chars().any(|c| c.is_ascii_digit()) => rest,
                _ => l,
            };
            no_num.trim().trim_end_matches(',').to_string()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// The track names, one per line, as they are written beside the side, so that reading
/// gives them back: plain; numbered where a plain line would be read differently (a title
/// that starts with a number or a dash); and where that is not enough either (an empty
/// title, spaces at an end, a last comma) numbered below the line `EXACT`. A line break
/// inside a title cannot be kept and becomes a space.
pub fn names_text(titles: &[String]) -> String {
    let lines = |numbered: bool| -> String {
        titles
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let t = t.replace(['\r', '\n'], " ");
                if numbered { format!("{:02} {t}\r\n", i + 1) } else { format!("{t}\r\n") }
            })
            .collect()
    };
    [lines(false), lines(true)]
        .into_iter()
        .find(|text| parse_track_names(text) == titles)
        .unwrap_or_else(|| format!("{EXACT}\r\n{}", lines(true)))
}

/// Files written beside the side (cont'd): writes the track names beside it.
pub fn write_track_names(path: &Path, titles: &[String]) -> Result<(), String> {
    std::fs::write(path, names_text(titles)).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("vinyl-slicer-export-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_panic_while_writing_leaves_no_temporary_file() {
        let dir = folder("panic");
        let done = std::panic::catch_unwind(|| whole_file(&dir.join("a.flac"), "tmp.flac", |e: std::io::Error| e, |_| panic!("the encoder")));
        assert!(done.is_err());
        assert_eq!(names(&dir), Vec::<String>::new());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Windows does not remove a file that someone holds without sharing its removal.
    #[cfg(windows)]
    #[test]
    fn a_temporary_file_that_cannot_be_removed_is_part_of_the_cause() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = folder("held");
        let mut held = None;
        let done = whole_file(&dir.join("a.flac"), "tmp.flac", |e: std::io::Error| e, |temp| {
            held = Some(std::fs::File::options().read(true).share_mode(0).open(temp)?);
            Err(std::io::Error::other("the disk is full"))
        });
        let cause = done.unwrap_err().to_string();
        assert!(cause.contains("the disk is full") && cause.contains("vinyl-slicer-") && cause.contains("not removed"), "{cause}");
        drop(held);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn old_temporary_files_are_removed_and_nothing_else() {
        use std::time::{Duration, SystemTime};
        let dir = folder("stale");
        let now = SystemTime::now();
        let put = |name: &str, age_h: u64| {
            let p = dir.join(name);
            std::fs::write(&p, "x").unwrap();
            let f = std::fs::File::options().write(true).open(&p).unwrap();
            f.set_modified(now - Duration::from_secs(age_h * 3600)).unwrap();
        };
        let other = std::process::id().wrapping_add(1);
        let stale = [format!("vinyl-slicer-{other}-0.tmp.flac"), format!("vinyl-slicer-{other}-7.tmp.MP3"), format!("vinyl-slicer-{other}-100.tmp")];
        stale.iter().for_each(|n| put(n, 25));
        let mut kept: Vec<String> = [
            "vinyl-slicer-12-0.tmp.flac.bak",
            "vinyl-slicer-12-0.flac",
            "vinyl-slicer-12-0.tmp.fl ac",
            "vinyl-slicer-012-0.tmp.flac",
            "vinyl-slicer-12-007.tmp.flac",
            "vinyl-slicer-12-101.tmp.flac",
            "vinyl-slicer-+12-0.tmp.flac",
            "vinyl-slicer-12.tmp.flac",
            "vinyl-slicer-a-0.tmp.flac",
            "Vinyl-Slicer-13-0.tmp.flac",
            "my vinyl-slicer-12-0.tmp.flac",
            "01 - Track.tmp.flac",
        ]
        .map(String::from)
        .to_vec();
        kept.iter().for_each(|n| put(n, 25));
        // Of this run, and too young to be sure about.
        let own = format!("vinyl-slicer-{}-0.tmp.flac", std::process::id());
        let young = format!("vinyl-slicer-{other}-1.tmp.flac");
        put(&own, 25);
        put(&young, 23);
        let folder_like = "vinyl-slicer-14-0.tmp.flac".to_string();
        std::fs::create_dir(dir.join(&folder_like)).unwrap();
        kept.extend([own, young, folder_like]);

        remove_stale_temps(&dir, now);
        let mut left = names(&dir);
        left.sort();
        kept.sort();
        assert_eq!(left, kept);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn names(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn a_canceled_track_leaves_no_file_and_keeps_the_one_to_replace() {
        let dir = folder("canceled");
        let a = crate::audio::demo();
        let slice = Slice { start: 10.0, end: 20.0, title: "T".into() };
        let cancel = AtomicBool::new(true);
        for (format, name) in [(Format::Wav, "a.wav"), (Format::Flac, "a.flac")] {
            let path = dir.join(name);
            let r = write_track(&a, &slice, 1, 1, format, 0.01, None, &path, &[], None, &cancel);
            assert_eq!(r, Err(Stop::Canceled), "{name}");
            assert!(names(&dir).is_empty(), "{:?}", names(&dir));
            std::fs::write(&path, "the old one").unwrap();
            let r = write_track(&a, &slice, 1, 1, format, 0.01, None, &path, &[], None, &cancel);
            assert_eq!(r, Err(Stop::Canceled), "{name}");
            assert_eq!(std::fs::read(&path).unwrap(), b"the old one");
            assert_eq!(names(&dir), [name]);
            std::fs::remove_file(&path).unwrap();
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_track_that_fails_keeps_the_file_to_replace() {
        let dir = folder("failed");
        let mut a = crate::audio::demo();
        a.path = Some(dir.join("source.wav"));
        let path = dir.join("01 - T.wav");
        std::fs::write(&path, "the old one").unwrap();
        let slice = Slice { start: 1.0, end: 2.0, title: "T".into() };
        let none = dir.join("no-ffmpeg-here");
        let r = write_track(&a, &slice, 1, 1, Format::Copy, 0.0, None, &path, &[], Some(&none), &AtomicBool::new(false));
        assert!(matches!(&r, Err(Stop::Failed(e)) if e.starts_with("ffmpeg: ")), "{r:?}");
        assert_eq!(std::fs::read(&path).unwrap(), b"the old one");
        assert_eq!(names(&dir), ["01 - T.wav"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Without this the temporary name would take the side itself away, where ffmpeg
    /// refused to write over what it reads.
    #[test]
    fn a_copy_never_replaces_the_side_it_reads() {
        let dir = folder("source");
        let mut a = crate::audio::demo();
        let side = dir.join("01 - T.wav");
        std::fs::write(&side, "the side").unwrap();
        a.path = Some(side.clone());
        let slice = Slice { start: 1.0, end: 2.0, title: "T".into() };
        let none = dir.join("no-ffmpeg-here");
        let r = write_track(&a, &slice, 1, 1, Format::Copy, 0.0, None, &side, &[], Some(&none), &AtomicBool::new(false));
        assert_eq!(r, Err(Stop::Failed("This file is the side itself".into())));
        assert_eq!(std::fs::read(&side).unwrap(), b"the side");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_unreadable_marker_time_is_reported_in_english() {
        let text = "Marker file version: 1\nTime format: Time\nRegion 1\tsoon\t\t\n";
        let e = parse_rx_markers(text).unwrap_err();
        assert!(e.starts_with("Can't read the time: Region 1"), "{e}");
    }

    #[test]
    fn an_unreadable_end_time_is_reported_like_a_start_time() {
        let text = "Marker file version: 1\nTime format: Time\nRegion 1\t00:00:05\tsoon\t\n";
        let e = parse_rx_markers(text).unwrap_err();
        assert!(e.starts_with("Can't read the time: Region 1"), "{e}");
    }

    #[test]
    fn a_marker_without_an_end_is_a_point() {
        let text = "Marker file version: 1\nTime format: Time\nMarker 1\t00:00:05\nMarker 2\t00:00:06\t\t\nMarker 3\t00:00:07\t  \t\n";
        assert_eq!(parse_rx_markers(text).unwrap(), [(5.0, 5.0), (6.0, 6.0), (7.0, 7.0)]);
    }

    /// Reads the file without the help of ffmpeg, which accepts more than other readers.
    #[test]
    fn a_flac_track_can_be_opened_without_ffmpeg() {
        let a = crate::audio::demo();
        let dir = folder("strict");
        // A length of whole blocks, one with a short last block, and less than one block.
        for (i, samples) in [40_960, 44_100, 1_000].into_iter().enumerate() {
            let path = dir.join(format!("{i}.flac"));
            let slice = Slice { start: 10.0, end: 10.0 + samples as f64 / f64::from(a.rate), title: "T".into() };
            write_slice(&a, &slice, 1, 1, Format::Flac, 0.0, None, &path, &[]).unwrap();
            let read = crate::audio::load_with(&path, |_| Err("ffmpeg not found".into())).unwrap();
            assert_eq!(read.samples.len(), samples * a.channels, "{samples}");
            let header = std::fs::read(&path).unwrap();
            assert_eq!(header[8..10], header[10..12], "one block size");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_track_file_leaves_out_the_marked_faults_and_nothing_else() {
        let a = crate::audio::demo();
        let dir = std::env::temp_dir().join(format!("vinyl-slicer-faults-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let slice = Slice { start: 10.0, end: 20.0, title: "T".into() };
        let r = a.rate as usize;
        let removal = [Removal { start: 12 * r, end: 13 * r, xfade: 0, power: false }];
        let with = dir.join("with.wav");
        let without = dir.join("without.wav");
        write_slice(&a, &slice, 1, 1, Format::Wav, 0.0, None, &with, &removal).unwrap();
        write_slice(&a, &slice, 1, 1, Format::Wav, 0.0, None, &without, &[]).unwrap();
        let frames = |p: &Path| hound::WavReader::open(p).unwrap().duration() as usize;
        assert_eq!(frames(&without), 10 * r);
        assert_eq!(frames(&with), 9 * r, "one second left out");
        // Without a fault in the slice the file is the same as before faults existed.
        let other = [Removal { start: 30 * r, end: 31 * r, xfade: 441, power: false }];
        let same = dir.join("same.wav");
        write_slice(&a, &slice, 1, 1, Format::Wav, 0.0, None, &same, &other).unwrap();
        assert_eq!(std::fs::read(&same).unwrap(), std::fs::read(&without).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn track_names_from_text() {
        let text = "\u{feff}01. First Song\t0:02.23\n- Second Song\n3) Third, Song\n\nJust A Title\n00 Intro\n";
        let names = parse_track_names(text);
        assert_eq!(names, vec!["First Song", "Second Song", "Third, Song", "Just A Title", "Intro"]);
        assert!(parse_track_names("").is_empty());
    }

    #[test]
    fn a_cue_sheet_gives_its_cuts_back() {
        let slices = [
            Slice { start: 3.2, end: 36.0, title: "A \"b\"".into() },
            Slice { start: 37.76, end: 64.6, title: "C".into() },
        ];
        let c = parse_cue(&cue_text("Side.wav", "The Testers", "Demo", &slices)).unwrap();
        assert_eq!(c.album, "The Testers - Demo");
        assert_eq!(c.titles, ["A 'b'", "C"]);
        assert_eq!(c.regions.len(), 2);
        assert!((c.regions[0].0 - 3.2).abs() < 0.02 && (c.regions[0].1.unwrap() - 36.0).abs() < 0.02);
        assert!((c.regions[1].0 - 37.76).abs() < 0.02 && c.regions[1].1.is_none());
    }

    #[test]
    fn a_cue_sheet_without_pauses_states_no_ends() {
        let c = parse_cue("FILE \"a.wav\" WAVE\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00\n  TRACK 02 AUDIO\n    INDEX 01 01:00:00\n").unwrap();
        assert_eq!(c.regions, [(0.0, None), (60.0, None)]);
    }

    #[test]
    fn a_cue_sheet_without_performer_names_the_album_by_its_title() {
        let c = parse_cue("TITLE \"Demo\"\nFILE \"a.wav\" WAVE\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00\n").unwrap();
        assert_eq!(c.album, "Demo");
        assert_eq!(c.titles, [""]);
    }

    #[test]
    fn a_damaged_cue_sheet_is_an_error() {
        for index in ["INDEX 01 soon", "INDEX 01 00:00", "INDEX 00 00:00:00"] {
            let text = format!("FILE \"a.wav\" WAVE\n  TRACK 01 AUDIO\n    {index}\n");
            assert!(parse_cue(&text).is_err(), "{index}");
        }
    }

    #[test]
    fn rx_round_trip() {
        let regions = vec![(0.5, 2.0), (2.5, 5.5), (1439.99, 1441.25)];
        let text = rx_marker_text(&regions);
        assert!(text.starts_with("Marker file version: 1\r\nTime format: Time\r\nRegion 1\t00:00:00,50000000\t"));
        let back = parse_rx_markers(&text).unwrap();
        for (a, b) in regions.iter().zip(back) {
            assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
        }
    }

    #[test]
    fn cue_like_vinylpipe() {
        let slices = vec![
            Slice { start: 0.5, end: 2.0, title: "Track 01".into() },
            Slice { start: 2.5, end: 5.5, title: "Track 02".into() },
        ];
        let (p, a) = split_name("The Testers - Glory Road");
        let cue = cue_text("a.flac", &p, &a, &slices);
        assert_eq!(
            cue,
            "\u{feff}PERFORMER \"The Testers\"\r\nTITLE \"Glory Road\"\r\nFILE \"a.flac\" WAVE\r\n  TRACK 01 AUDIO\r\n    TITLE \"Track 01\"\r\n    PERFORMER \"The Testers\"\r\n    INDEX 00 00:00:00\r\n    INDEX 01 00:00:37\r\n  TRACK 02 AUDIO\r\n    TITLE \"Track 02\"\r\n    PERFORMER \"The Testers\"\r\n    INDEX 00 00:02:00\r\n    INDEX 01 00:02:37\r\n"
        );
    }

    /// A hand-made RX marker list (pauses left out) and the CUE sheet built from it,
    /// as the person sent them: the CUE written here must be the same.
    #[test]
    fn person_markers_give_person_cue() {
        let markers = "Marker file version: 1\nTime format: Time\n\
            Region 1\t00:00:02,46093750\t00:15:27,69758333\t\n\
            Region 2\t00:15:46,07018750\t00:18:059,99997917\t\n\
            Region 3\t00:18:02,53266667\t00:21:02,74289583\t\n\
            Region 4\t00:21:04,77589583\t00:24:03,99520833\t\n\
            Region 5\t00:24:06,23877083\t00:26:39,07456250\t\n\
            Region 6\t00:26:41,40100000\t00:29:08,85947917\t\n\
            Region 7\t00:29:11,57654167\t00:31:48,59850000\t\n";
        let titles = [
            "Successful Christian Living (Sermon)",
            "Jesus Is Coming Soon",
            "Now I Have Everything",
            "Almost Home",
            "The King's Highway",
            "That Same Road",
            "When We March Thru",
        ];
        let slices: Vec<Slice> = parse_rx_markers(markers)
            .unwrap()
            .into_iter()
            .zip(titles)
            .map(|((start, end), t)| Slice { start, end, title: t.into() })
            .collect();
        let (p, a) = split_name("Gray's Pentecostal Church - Successful Christian Living");
        let cue = cue_text("Gray's Pentecostal Church - Successful Christian Living.flac", &p, &a, &slices);
        let expected = [
            ("Successful Christian Living (Sermon)", "00:00:00", "00:02:34"),
            ("Jesus Is Coming Soon", "15:27:52", "15:46:05"),
            ("Now I Have Everything", "17:59:74", "18:02:39"),
            ("Almost Home", "21:02:55", "21:04:58"),
            ("The King's Highway", "24:03:74", "24:06:17"),
            ("That Same Road", "26:39:05", "26:41:30"),
            ("When We March Thru", "29:08:64", "29:11:43"),
        ];
        let mut want = String::from(
            "\u{feff}PERFORMER \"Gray's Pentecostal Church\"\r\nTITLE \"Successful Christian Living\"\r\nFILE \"Gray's Pentecostal Church - Successful Christian Living.flac\" WAVE\r\n",
        );
        for (i, (t, i0, i1)) in expected.iter().enumerate() {
            want.push_str(&format!(
                "  TRACK {:02} AUDIO\r\n    TITLE \"{t}\"\r\n    PERFORMER \"Gray's Pentecostal Church\"\r\n    INDEX 00 {i0}\r\n    INDEX 01 {i1}\r\n",
                i + 1
            ));
        }
        assert_eq!(cue, want);
        // And the marker list written back reads as the same regions.
        let back = parse_rx_markers(&rx_marker_text(&slices.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>())).unwrap();
        for (s, b) in slices.iter().zip(back) {
            assert!((s.start - b.0).abs() < 1e-7 && (s.end - b.1).abs() < 1e-7);
        }
    }

    #[test]
    fn rx_rounded_minute() {
        let r = parse_rx_markers(
            "Marker file version: 1\nTime format: Time\nRegion 1\t00:20:56,01435417\t00:24:059,99997917\t\n",
        )
        .unwrap();
        assert!((r[0].1 - (23.0 * 60.0 + 59.99997917)).abs() < 1e-6);
    }
}
