//! ffmpeg as helper: opens formats the built-in decoder cannot read (Opus, WMA ...)
//! and cuts slices without re-encoding (stream copy).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::discogs::Tags;

/// Hides the console window ffmpeg would otherwise open from the windowed program.
fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c.stdin(Stdio::null());
    c
}

fn config_path() -> Option<PathBuf> {
    Some(crate::prefs::dir()?.join("ffmpeg-path.txt"))
}

/// A chosen ffmpeg.exe is remembered between starts.
pub fn remember(path: &Path) -> std::io::Result<()> {
    let Some(p) = config_path() else { return Ok(()) };
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(p, path.display().to_string())
}

/// Whether `exe` runs and says that it is ffmpeg.
pub fn works(exe: &Path) -> bool {
    let said = command(exe).arg("-version").stderr(Stdio::null()).output();
    said.is_ok_and(|o| o.status.success() && o.stdout.starts_with(b"ffmpeg version"))
}

/// ffmpeg: the remembered one, next to this program, or on the PATH.
pub fn find() -> Option<PathBuf> {
    let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(Ok(p)) = config_path().map(std::fs::read_to_string) {
        candidates.push(PathBuf::from(p.trim()));
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        candidates.push(dir.join(name));
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).map(|d| d.join(name)));
    }
    candidates.into_iter().find(|c| c.is_file() && works(c))
}

/// Runs `c` to its end, or stops it when `cancel` is set (None). Only what it writes to
/// stderr is kept.
fn run_unless(mut c: Command, cancel: &AtomicBool) -> std::io::Result<Option<Output>> {
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
    let mut pipe = child.stderr.take().expect("stderr is piped");
    // Read while it runs: a full pipe would stop it.
    let said = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = pipe.read_to_end(&mut text);
        text
    });
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            child.wait()?;
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Ok(Some(Output { status, stdout: Vec::new(), stderr: said.join().unwrap_or_default() }))
}

/// (sample rate, channels) from ffmpeg's description of the first audio stream.
fn probe(exe: &Path, input: &Path) -> Result<(u32, usize), String> {
    let out = command(exe).arg("-hide_banner").arg("-i").arg(input).output().map_err(|e| format!("ffmpeg: {e}"))?;
    let text = String::from_utf8_lossy(&out.stderr);
    let line = text.lines().find(|l| l.contains("Audio:")).ok_or("ffmpeg finds no audio track in the file")?;
    let rate = line
        .split(',')
        .find_map(|p| p.trim().strip_suffix(" Hz").and_then(|n| n.trim().parse().ok()))
        .unwrap_or(44_100);
    let channels = if line.contains(" mono") { 1 } else { 2 };
    Ok((rate, channels))
}

/// Decodes any file ffmpeg can read into interleaved f32 samples.
pub fn decode(input: &Path) -> Result<(u32, usize, Vec<f32>), String> {
    let exe = find().ok_or("ffmpeg not found")?;
    let (rate, channels) = probe(&exe, input)?;
    let out = command(&exe)
        .args(["-v", "error", "-i"])
        .arg(input)
        .args(["-map", "0:a:0", "-ac", &channels.to_string(), "-ar", &rate.to_string(), "-f", "f32le", "-acodec", "pcm_f32le", "-"])
        .output()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err(format!("ffmpeg cannot read the file: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let samples = out.stdout.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    Ok((rate, channels, samples))
}

/// Vorbis-style tag names -> ffmpeg's generic names, which every container maps
/// (ID3 for MP3, iTunes atoms for M4A, Vorbis comments for Ogg/Opus/FLAC).
fn generic_key(k: &str) -> String {
    match k {
        "TITLE" => "title",
        "ARTIST" => "artist",
        "ALBUM" => "album",
        "ALBUMARTIST" => "album_artist",
        "DATE" => "date",
        "GENRE" => "genre",
        "ORGANIZATION" => "publisher",
        "DISCNUMBER" => "disc",
        "ENCODED BY" => "encoded_by",
        other => return other.to_string(),
    }
    .to_string()
}

fn metadata_args(tags: &Tags) -> Vec<String> {
    let mut args = Vec::new();
    let get = |k: &str| tags.iter().find(|(x, _)| x == k).and_then(|(_, v)| v.first()).cloned();
    for (k, vs) in tags {
        if k == "TRACKNUMBER" || k == "TRACKTOTAL" {
            continue;
        }
        args.push("-metadata".into());
        args.push(format!("{}={}", generic_key(k), vs.join("; ")));
    }
    if let Some(n) = get("TRACKNUMBER") {
        let total = get("TRACKTOTAL").map(|t| format!("/{t}")).unwrap_or_default();
        args.push("-metadata".into());
        args.push(format!("track={n}{total}"));
    }
    args
}

/// How much earlier an Ogg track is cut, in seconds. The first whole packet comes up to 20 ms
/// after the cut, and Vorbis needs one more to start: the music must not begin too late.
const OGG_LEAD: f64 = 0.04;

/// Ogg files (Vorbis, Opus, FLAC in Ogg) by extension.
fn is_ogg(path: &Path) -> bool {
    path.extension().is_some_and(|e| ["ogg", "oga", "opus"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Cuts start..end out of `input` without re-encoding. The cut lands between the packets
/// of the source: a few hundredths of a second off for MP3, AAC, Vorbis and Opus; up to
/// about 0.1 s for FLAC (blocks of usually 4096 samples) and at the end of WAV and AIFF.
/// False when `cancel` stopped it.
#[allow(clippy::too_many_arguments)]
pub fn copy_slice(
    exe: &Path,
    input: &Path,
    start: f64,
    end: f64,
    title: &str,
    tags: Option<&Tags>,
    out: &Path,
    cancel: &AtomicBool,
) -> Result<bool, String> {
    let mut c = command(exe);
    c.args(["-hide_banner", "-v", "error", "-y"]);
    let from = if is_ogg(input) {
        // A seek in Ogg lands on a page, up to a second or more before the start, and all of
        // it would be copied. `-ss` behind the input reads from the beginning instead and
        // drops the packets before `from`. At the beginning nothing may be dropped: the
        // first packets are only there to start the decoder.
        let from = if start > OGG_LEAD { start - OGG_LEAD } else { 0.0 };
        c.arg("-i").arg(input);
        if from > 0.0 {
            c.args(["-ss", &format!("{from:.3}")]);
        }
        from
    } else {
        c.args(["-ss", &format!("{start:.3}"), "-i"]).arg(input);
        start
    };
    c.args(["-t", &format!("{:.3}", (end - from).max(0.01)), "-map", "0:a:0", "-c", "copy", "-map_metadata", "-1"]);
    match tags {
        Some(t) => {
            c.args(metadata_args(t));
        }
        None => {
            c.args(["-metadata", &format!("title={title}")]);
        }
    }
    c.arg(out);
    let Some(res) = run_unless(c, cancel).map_err(|e| format!("ffmpeg: {e}"))? else { return Ok(false) };
    if !res.status.success() {
        return Err(format!("ffmpeg: {}", String::from_utf8_lossy(&res.stderr).trim()));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    /// A program that runs for a long time, to stand in for ffmpeg at work.
    fn long_running() -> Command {
        if cfg!(windows) {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-NonInteractive", "-Command", "Start-Sleep 60"]);
            c
        } else {
            let mut c = Command::new("sleep");
            c.arg("60");
            c
        }
    }

    #[test]
    fn only_a_program_that_says_it_is_ffmpeg_works() {
        // Ends well whatever it is asked, and is something else.
        assert!(!super::works(std::path::Path::new(if cfg!(windows) { "cmd" } else { "echo" })));
        let dir = std::env::temp_dir().join(format!("vinyl-slicer-ffmpeg-version-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let stand_in = dir.join(if cfg!(windows) { "stand-in.cmd" } else { "stand-in.sh" });
        let script = if cfg!(windows) { "@echo ffmpeg version 7.1\r\n" } else { "#!/bin/sh\necho ffmpeg version 7.1\n" };
        std::fs::write(&stand_in, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&stand_in, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert!(super::works(&stand_in));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_canceled_ffmpeg_is_stopped() {
        let cancel = AtomicBool::new(true);
        let since = std::time::Instant::now();
        assert!(run_unless(long_running(), &cancel).unwrap().is_none());
        assert!(since.elapsed().as_secs() < 30, "it was waited for");
    }

    #[test]
    fn tag_arguments() {
        let tags: Tags = vec![
            ("TITLE".into(), vec!["Song".into()]),
            ("STYLE".into(), vec!["Folk".into(), "Gospel".into()]),
            ("TRACKNUMBER".into(), vec!["06".into()]),
            ("TRACKTOTAL".into(), vec!["10".into()]),
            ("ALBUMARTIST".into(), vec!["A".into()]),
        ];
        let a = metadata_args(&tags);
        assert!(a.contains(&"title=Song".to_string()));
        assert!(a.contains(&"STYLE=Folk; Gospel".to_string()));
        assert!(a.contains(&"track=06/10".to_string()));
        assert!(a.contains(&"album_artist=A".to_string()));
    }

    /// Writes a silent side with a short tone 0.2 s before and after each start and end.
    fn side_with_tones(path: &Path, cuts: &[(f64, f64)]) {
        const RATE: u32 = 48_000;
        let at = |t: f64| (t * RATE as f64) as usize;
        let mut samples = vec![0.0_f32; at(30.0)];
        for t in cuts.iter().flat_map(|&(start, end)| [start - 0.2, start + 0.2, end - 0.2, end + 0.2]) {
            if t >= 0.0 {
                for (i, v) in samples[at(t)..at(t + 0.03)].iter_mut().enumerate() {
                    *v = 0.8 * (i as f32 * 1000.0 * std::f32::consts::TAU / RATE as f32).sin();
                }
            }
        }
        let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        samples.into_iter().for_each(|v| w.write_sample(v).unwrap());
        w.finalize().unwrap();
    }

    /// (length of the track, start of each tone in it), in seconds.
    fn tones(rate: u32, channels: usize, samples: &[f32]) -> (f64, Vec<f64>) {
        let seconds = |i: usize| (i / channels) as f64 / rate as f64;
        let mut found: Vec<f64> = Vec::new();
        for t in samples.iter().enumerate().filter(|(_, v)| v.abs() > 0.3).map(|(i, _)| seconds(i)) {
            if found.last().is_none_or(|&last| t > last + 0.1) {
                found.push(t);
            }
        }
        (seconds(samples.len()), found)
    }

    #[test]
    fn ogg_and_opus_copies_start_and_end_at_their_cuts() {
        let Some(exe) = find() else {
            eprintln!("skipped: no ffmpeg");
            return;
        };
        let dir = std::env::temp_dir().join(format!("vinyl-slicer-ogg-cuts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // The cuts lie at different places within the pages, which last a second.
        let cuts = [(0.0, 2.3), (3.137, 7.418), (8.777, 13.05), (14.5, 18.963), (20.9, 28.61)];
        let wav = dir.join("side.wav");
        side_with_tones(&wav, &cuts);
        for (name, encoder) in [("side.ogg", "libvorbis"), ("side.opus", "libopus")] {
            let side = dir.join(name);
            let made = command(&exe).args(["-v", "error", "-y", "-i"]).arg(&wav).args(["-c:a", encoder]).arg(&side).output().unwrap();
            if !made.status.success() {
                eprintln!("skipped: this ffmpeg has no {encoder}");
                continue;
            }
            for (start, end) in cuts {
                let track = dir.join(format!("track-{name}"));
                assert!(copy_slice(&exe, &side, start, end, "T", None, &track, &AtomicBool::new(false)).unwrap());
                let mut heard = vec![decode(&track).unwrap()];
                if encoder == "libvorbis" {
                    // The decoder of this program has to agree.
                    let a = crate::audio::load(&track).unwrap();
                    heard.push((a.rate, a.channels, a.samples.to_vec()));
                }
                for (rate, channels, samples) in heard {
                    let (length, found) = tones(rate, channels, &samples);
                    let what = format!("{name} {start}..{end}: length {length:.3}, tones at {found:.3?}");
                    println!("{what}");
                    // Not the tones 0.2 s outside the track.
                    assert_eq!(found.len(), 2, "{what}");
                    assert!((found[0] - 0.2).abs() < 0.05, "start: {what}");
                    assert!((length - found[1] - 0.2).abs() < 0.05, "end: {what}");
                }
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
