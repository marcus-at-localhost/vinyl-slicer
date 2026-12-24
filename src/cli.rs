//! Command line mode: find the tracks of one or more sides and write cut lists beside them.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};

use crate::app::fmt_time;
use crate::audio;
use crate::detect::{self, Settings};
use crate::discogs;
use crate::export::{self, Format, SidecarChoice, Slice};
use crate::saved::{self, Found};

pub const HELP: &str = "\
Vinyl Slicer - finds the pauses in a vinyl recording and writes a cut list.

Usage:
  vinyl-slicer                         open the window
  vinyl-slicer --gui FILE.wav          open the recording in the window
  vinyl-slicer FILE.wav [...] [options]
  vinyl-slicer FOLDER [...] [options]  all audio files in the folder (not recursive)

Without an output option, the CUE file and the RX marker list are written beside
the recording. Dropping a file onto the .exe does the same.

Output:
  --cue                CUE file <name>.cue (foobar2000, LosslessCut import)
  --llc                LosslessCut project <name>-proj.llc (LosslessCut loads it by itself)
  --markers            RX marker list <name>.txt (like the iZotope RX export)
  --split DIR          also write the tracks as files into DIR
                       (a relative DIR lies beside the recording)
  --format F          format for --split: flac (default), wav, or copy = the
                       source format cut without re-encoding (needs ffmpeg)
  --names FILE         track names, one line per track (e.g. copied from Discogs);
                       without it, <name>-tracks.txt beside the recording is read if
                       it exists; the names go into the CUE file, the project and the file names
  --discogs REF        Discogs release (ID, [r123] or URL): titles from Discogs, and the
                       --split FLAC files get the full Discogs tag set and are named
                       \"NN - Artist - Title\"; token from DISCOGS_TOKEN
  --side X             vinyl sides of the release in this file (A, B, A+B, ...); default:
                       from the file name (\"... Side B\", \"... Side A+B\"), else all tracks
  --print              only show the result, write nothing
  --force              overwrite existing files (otherwise they are skipped)

Detection:
  --use-saved          use the cuts saved beside the recording instead of finding them
  --tracks N           expected track count (e.g. from Discogs); 0 = automatic
  --sensitivity P      threshold between groove noise (0) and music (100), default 30
  --min-gap S          shortest pause in seconds (default 0.8)
  --min-track S        shortest track in seconds (default 20)
  --pre-roll S         pause kept before each track start (default 0.3)
  --post-roll S        tail kept after each track end (default 0.5)
  --keep-gaps          cut gapless: the pause stays on the track before
                       (default: pauses left out, like hand-made RX regions)

Skips:
  --skips              also look for skips (the needle jumped back and a piece
                       plays again) and thumps (the needle knocked, e.g. jumping
                       forward) and list them as warnings; nothing is changed
                       or written for them - open the recording in the window to
                       mark and remove them

If an RX marker list (<name>.txt) lies beside the recording, every detected track start
and end is compared with it (columns \"Start/End vs RX\").
";

const AUDIO_EXT: &[&str] = &["wav", "flac", "aif", "aiff", "mp3", "ogg", "m4a", "caf", "mka"];

pub struct Options {
    pub inputs: Vec<PathBuf>,
    pub settings: Settings,
    pub choice: SidecarChoice,
    pub split: Option<PathBuf>,
    pub format: Format,
    pub print_only: bool,
    pub force: bool,
    /// Track names, one per line: the "<name>-tracks.txt" beside the side unless given.
    pub names: Option<PathBuf>,
    /// Discogs release to take titles and tags from.
    pub discogs: Option<u64>,
    /// Vinyl sides of that release in the file ("A", "A+B"); None = guess.
    pub side: Option<String>,
    /// Undocumented: print the analysis level curve between two times (seconds).
    pub debug_levels: Option<(f64, f64)>,
    /// Also look for skips and warn about them (nothing is written for them).
    pub skips: bool,
    /// Take the cuts from the lists beside the side, not from the detection.
    pub use_saved: bool,
}

/// What `main` should do with the command line.
pub enum Mode {
    Gui { open: Option<PathBuf>, screenshot: Option<PathBuf> },
    Cli(Options),
    Help,
}

pub fn parse(args: Vec<String>) -> Result<Mode, String> {
    let mut o = Options {
        inputs: Vec::new(),
        settings: Settings::default(),
        choice: SidecarChoice { cue: false, llc: false, markers: false },
        split: None,
        format: Format::Flac,
        print_only: false,
        force: false,
        names: None,
        discogs: None,
        side: None,
        debug_levels: None,
        skips: false,
        use_saved: false,
    };
    let mut gui = false;
    let mut screenshot = None;
    let mut it = args.into_iter();
    fn num(it: &mut impl Iterator<Item = String>, name: &str) -> Result<f32, String> {
        let v = it.next().ok_or(format!("{name} needs a value"))?;
        v.replace(',', ".").parse().map_err(|_| format!("{name}: {v:?} is not a number"))
    }
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" | "/?" => return Ok(Mode::Help),
            "--gui" => gui = true,
            "--screenshot" => screenshot = Some(PathBuf::from(it.next().ok_or("--screenshot needs a file")?)),
            "--cue" => o.choice.cue = true,
            "--llc" => o.choice.llc = true,
            "--markers" => o.choice.markers = true,
            "--split" => o.split = Some(PathBuf::from(it.next().ok_or("--split needs a folder")?)),
            "--format" => {
                o.format = match it.next().as_deref().map(str::to_ascii_lowercase).as_deref() {
                    Some("flac") => Format::Flac,
                    Some("wav") => Format::Wav,
                    Some("copy" | "original") => Format::Copy,
                    _ => return Err("--format: flac, wav or copy".into()),
                }
            }
            "--print" | "--dry-run" => o.print_only = true,
            "--force" => o.force = true,
            "--names" => o.names = Some(PathBuf::from(it.next().ok_or("--names needs a file")?)),
            "--discogs" => {
                let v = it.next().ok_or("--discogs needs a release ID or URL")?;
                o.discogs = Some(crate::discogs::parse_release_ref(&v).ok_or(format!("--discogs: {v:?} is not a Discogs release"))?);
            }
            "--side" => {
                let v = it.next().ok_or("--side needs a letter")?;
                o.side = Some(crate::discogs::parse_side(&v).ok_or(format!("--side: {v:?} is not a side, use A or A+B"))?);
            },
            "--tracks" => o.settings.track_count = num(&mut it, "--tracks")?.max(0.0) as u32,
            "--sensitivity" => {
                let v = num(&mut it, "--sensitivity")?;
                o.settings.sensitivity = (if v > 1.0 { v / 100.0 } else { v }).clamp(0.05, 0.75);
            }
            "--min-gap" => o.settings.min_gap = num(&mut it, "--min-gap")?.max(0.1),
            "--min-track" => o.settings.min_track = num(&mut it, "--min-track")?.max(1.0),
            "--pre-roll" => o.settings.pre_roll = num(&mut it, "--pre-roll")?.max(0.0),
            "--post-roll" => o.settings.post_roll = num(&mut it, "--post-roll")?.max(0.0),
            "--debug-levels" => {
                let from = num(&mut it, "--debug-levels")? as f64;
                let to = num(&mut it, "--debug-levels")? as f64;
                o.debug_levels = Some((from, to));
            }
            "--skips" => o.skips = true,
            "--use-saved" => o.use_saved = true,
            "--drop-gaps" => o.settings.gapless = false,
            "--keep-gaps" | "--gapless" => o.settings.gapless = true,
            s if s.starts_with("--") => return Err(format!("Unknown option {s} (help: --help)")),
            _ => o.inputs.push(PathBuf::from(a)),
        }
    }
    if screenshot.is_some() || gui || o.inputs.is_empty() {
        return Ok(Mode::Gui { open: o.inputs.into_iter().next(), screenshot });
    }
    if !(o.choice.cue || o.choice.llc || o.choice.markers) {
        o.choice = SidecarChoice { cue: true, llc: false, markers: true };
    }
    Ok(Mode::Cli(o))
}

fn expand(inputs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in inputs {
        if p.is_dir() {
            let mut files: Vec<PathBuf> = std::fs::read_dir(p)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|f| {
                    f.is_file()
                        && f.extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| AUDIO_EXT.contains(&e.to_ascii_lowercase().as_str()))
                })
                .collect();
            files.sort();
            out.extend(files);
        } else {
            out.push(p.clone());
        }
    }
    out
}

/// Totals of the comparison with existing RX marker lists.
#[derive(Default)]
struct Score {
    sides: usize,
    regions: usize,
    hits: usize,
    abs_sum: f64,
    end_hits: usize,
    end_abs_sum: f64,
    count_ok: usize,
}

pub fn run(o: Options) -> i32 {
    let files = expand(&o.inputs);
    if files.is_empty() {
        eprintln!("No audio files found.");
        return 2;
    }
    let mut failed = 0;
    let mut score = Score::default();
    let release = match o.discogs.map(load_release) {
        Some(Err(e)) => {
            eprintln!("Discogs: {e}");
            return 1;
        }
        Some(Ok(r)) => Some(r),
        None => None,
    };
    for f in &files {
        if let Err(e) = side(f, &o, release.as_ref(), &mut score) {
            eprintln!("  ERROR: {e}");
            failed += 1;
        }
    }
    if score.sides > 0 {
        println!(
            "\nComparison with existing RX marker lists: {} recordings, track count right on {}\n  Track starts: {} of {} found (±1.5 s), mean deviation {:.2} s\n  Track ends:   {} of {} found (±1.5 s), mean deviation {:.2} s",
            score.sides,
            score.count_ok,
            score.hits,
            score.regions,
            score.abs_sum / score.hits.max(1) as f64,
            score.end_hits,
            score.regions,
            score.end_abs_sum / score.end_hits.max(1) as f64
        );
    }
    if failed > 0 { 1 } else { 0 }
}

/// The difference with the smallest magnitude.
fn nearest(d: impl Iterator<Item = f64>) -> f64 {
    d.fold(f64::INFINITY, |m, d| if d.abs() < m.abs() { d } else { m })
}

/// What to do with the saved cuts of a side: the regions that replace the detected ones,
/// and a hint to print. An error: `use_saved` is set and there are no cuts to use.
#[allow(clippy::type_complexity)]
fn saved_choice(
    found: &Found,
    regions: &[(f64, f64)],
    use_saved: bool,
    now: DateTime<Local>,
) -> Result<(Option<Vec<(f64, f64)>>, Option<String>), String> {
    match found {
        Found::Cuts(c) if use_saved => Ok((Some(c.regions.clone()), None)),
        Found::Cuts(c) if !saved::same_cuts(&c.regions, regions) => {
            Ok((None, Some(format!("Saved cuts not used: {} (--use-saved takes them)", saved::summary(c, now)))))
        }
        _ if !use_saved => Ok((None, None)),
        Found::None => Err("No saved cuts beside the recording".into()),
        Found::Misfit => Err("Saved cuts don't fit this recording".into()),
        _ => Err("Can't read saved cuts".into()),
    }
}

/// Whether the titles file names a track after the first `tracks`. An empty line or the
/// placeholder of its own track is no name. The letters of another encoding do not matter.
fn names_after(path: &Path, tracks: usize) -> bool {
    let Ok(bytes) = std::fs::read(path) else { return false };
    let names = export::parse_track_names(&String::from_utf8_lossy(&bytes));
    names.iter().enumerate().skip(tracks).any(|(i, name)| !name.is_empty() && *name != format!("Track {:02}", i + 1))
}

/// The lines that compare the titles of a Discogs side with the tracks.
fn discogs_lines(label: &str, titles: usize, tracks: usize, saved: bool) -> Vec<String> {
    let mut lines = vec![format!("Discogs {label}: {titles} tracks, detected {tracks}")];
    if saved {
        // The count of saved cuts does not change with --tracks.
        lines = vec![format!("Discogs {label}: {titles} tracks, {tracks} saved")];
    }
    if titles != tracks {
        let advice = if saved { String::new() } else { format!(" - try --tracks {titles}") };
        lines.push(format!("Warning: track count differs{advice}"));
    }
    lines
}

/// A Discogs release ready for tagging: summary, album name, tags per track, sides.
struct Loaded {
    summary: String,
    album: String,
    tags: Vec<discogs::Tags>,
    sides: Vec<(String, Vec<usize>)>,
}

fn load_release(id: u64) -> Result<Loaded, String> {
    let client = discogs::Client::new();
    if !client.has_token() {
        println!("Note: no {} set - Discogs is asked without a token (slower rate limit).", discogs::TOKEN_ENV);
    }
    let rel = discogs::fetch(&client, id)?;
    let opts = discogs::AlbumOptions { added: discogs::now_added(), ..discogs::load_options() };
    let l = Loaded {
        summary: discogs::summary(&rel.json),
        album: discogs::album_name(&rel.json),
        tags: discogs::build_album_tags(&rel, &opts),
        sides: discogs::sides(&rel.json),
    };
    println!("Discogs release {id}: {} ({} tracks)", l.summary, l.tags.len());
    Ok(l)
}

fn side(path: &Path, o: &Options, release: Option<&Loaded>, score: &mut Score) -> Result<(), String> {
    println!("\n{}", path.display());
    let a = audio::load(path)?;
    let an = detect::analyse(&a);
    if let Some((from, to)) = o.debug_levels {
        let line: Vec<String> = (((from / detect::HOP_S) as usize)..((to / detect::HOP_S) as usize).min(an.db.len()))
            .step_by(10)
            .map(|i| format!("{}:{:.0}", fmt_time(i as f64 * detect::HOP_S), an.db[i]))
            .collect();
        let locked = detect::locked_groove(&an.db).map(|i| fmt_time(i as f64 * detect::HOP_S));
        println!("  floor {:.1} music {:.1} locked groove {:?}\n  {}", an.floor_db, an.music_db, locked, line.join(" "));
        return Ok(());
    }
    let d = detect::detect(&an, a.duration(), &o.settings);
    let (start, end, cuts) = detect::place(&d, a.duration(), &o.settings);
    let pairs: Vec<(f64, f64)> = cuts.iter().map(|c| (c.pos, c.gap_start)).collect();
    let regions = detect::regions(start, end, &pairs, &o.settings);
    let found = saved::read(path, a.duration(), end);
    let warn_damaged = || {
        if let Some(error) = saved::marker_error(path) {
            println!("  Warning: marker list not readable: {error}");
        }
    };
    // Saved cuts can fail the side, so the reason comes first.
    if o.use_saved {
        warn_damaged();
    }
    let (replacement, hint) = saved_choice(&found, &regions, o.use_saved, Local::now())?;
    // The saved cuts, only if they replace the detected ones.
    let used = match &found {
        Found::Cuts(c) if replacement.is_some() => Some(c),
        _ => None,
    };
    let regions = replacement.unwrap_or(regions);
    let mut slices: Vec<Slice> = regions
        .iter()
        .enumerate()
        .map(|(i, r)| Slice { start: r.0, end: r.1, title: format!("Track {:02}", i + 1) })
        .collect();

    println!(
        "  {} · {} Hz · {} bit · {} channels · groove noise {:.0} dB · music {:.0} dB · threshold {:.0} dB",
        fmt_time(a.duration()),
        a.rate,
        a.bits,
        a.channels,
        an.floor_db,
        an.music_db,
        d.threshold_db
    );
    if !d.note.is_empty() {
        println!("  Note: {}", d.note);
    }

    let paths = export::sidecars(path);
    // Track names: --names FILE, else the list beside the side.
    // With saved cuts and no --names, the titles of the CUE sheet lie below the list.
    if let Some(c) = used.filter(|_| o.names.is_none()) {
        for (s, title) in slices.iter_mut().zip(&c.titles).filter(|(_, title)| !title.is_empty()) {
            s.title.clone_from(title);
        }
    }
    let names = o
        .names
        .as_deref()
        .map(|p| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display())))
        .unwrap_or_else(|| std::fs::read_to_string(&paths.names).map_err(|_| String::new()));
    match names {
        Ok(text) => {
            let names = export::parse_track_names(&text);
            let mut n = 0;
            for (i, (s, name)) in slices.iter_mut().zip(&names).enumerate() {
                // The placeholder of its own track does not hide a title of the CUE sheet.
                if *name != format!("Track {:02}", i + 1) || s.title == *name {
                    s.title = name.clone();
                    n += 1;
                }
            }
            if n > 0 {
                println!("  {} track names taken from {}", n, o.names.as_deref().unwrap_or(&paths.names).display());
            }
        }
        Err(e) if !e.is_empty() => eprintln!("  Warning: track names not readable: {e}"),
        Err(_) => {}
    }
    // Discogs: titles of the matching side; the --split files get the full tag set.
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut slice_tags: Vec<Option<discogs::Tags>> = vec![None; slices.len()];
    if let Some(r) = release {
        let side = match &o.side {
            None => discogs::guess_side(&r.sides, &stem),
            Some(s) => discogs::known_side(&r.sides, s).unwrap_or_else(|| {
                eprintln!("  Warning: the release does not have {}, all its tracks are used", discogs::side_words(s));
                discogs::ALL_SIDES.into()
            }),
        };
        let titles = discogs::side_titles(&r.tags, &r.sides, &side);
        let label = if side.is_empty() || side == discogs::ALL_SIDES { "all tracks".to_string() } else { discogs::side_words(&side) };
        for line in discogs_lines(&label, titles.len(), slices.len(), used.is_some()) {
            println!("  {line}");
        }
        for (s, t) in slices.iter_mut().zip(&titles) {
            s.title = t.clone();
        }
        let names: Vec<String> = slices.iter().map(|s| s.title.clone()).collect();
        slice_tags = discogs::slice_tags(&r.tags, &r.sides, &side, &names);
    }
    // Saved cuts are not compared with the list that they can come from.
    let reference = used
        .is_none()
        .then(|| std::fs::read_to_string(&paths.markers).ok().and_then(|t| export::parse_rx_markers(&t).ok()))
        .flatten();
    println!(
        "  #   {:>10}  {:>10}  {:>9}  Start found{}",
        "Start",
        "End",
        "Length",
        if reference.is_some() { "     Start vs RX  End vs RX" } else { "" }
    );
    for (i, s) in slices.iter().enumerate() {
        let cut = if used.is_some() {
            "saved".to_string()
        } else if i == 0 {
            if s.start > 0.05 { "after lead-in".to_string() } else { "at file start".to_string() }
        } else {
            let c = cuts[i - 1].confidence;
            format!("{} ({:.0} %)", if c >= 0.6 { "after pause" } else { "CHECK pause" }, c * 100.0)
        };
        let delta = reference
            .as_ref()
            .map(|r| {
                let d = nearest(r.iter().map(|x| s.start - x.0));
                let e = nearest(r.iter().map(|x| s.end - x.1));
                format!("  {d:+8.2} s    {e:+8.2} s")
            })
            .unwrap_or_default();
        println!(
            "  {:02}  {:>10}  {:>10}  {:>9}  {:<18}{}",
            i + 1,
            fmt_time(s.start),
            fmt_time(s.end),
            fmt_time(s.end - s.start),
            cut,
            delta
        );
    }
    if let Some(r) = &reference {
        let deltas: Vec<f64> = r
            .iter()
            .map(|x| slices.iter().map(|s| s.start - x.0).fold(f64::INFINITY, |m, d| if d.abs() < m.abs() { d } else { m }))
            .collect();
        let hits: Vec<f64> = deltas.iter().copied().filter(|d| d.abs() <= 1.5).collect();
        let end_hits: Vec<f64> = r
            .iter()
            .map(|x| nearest(slices.iter().map(|s| s.end - x.1)))
            .filter(|d| d.abs() <= 1.5)
            .collect();
        score.end_hits += end_hits.len();
        score.end_abs_sum += end_hits.iter().map(|d| d.abs()).sum::<f64>();
        score.sides += 1;
        score.regions += r.len();
        score.hits += hits.len();
        score.abs_sum += hits.iter().map(|d| d.abs()).sum::<f64>();
        if r.len() == slices.len() {
            score.count_ok += 1;
        }
        println!(
            "  RX marker list: {} regions, detected {} tracks, {} starts and {} ends found",
            r.len(),
            slices.len(),
            hits.len(),
            end_hits.len()
        );
    }

    if !o.use_saved {
        warn_damaged();
    }
    // A hint means that this run does not use the saved cuts, and that they differ.
    let unused = match &found {
        Found::Cuts(c) if hint.is_some() => Some(c),
        _ => None,
    };
    // With --force, the run can replace the list that holds them. Then it says so.
    // A new marker list counts before the CUE sheet, so it replaces that one too.
    let replaced = unused.filter(|c| o.force && !o.print_only && (o.choice.markers || (!c.from_markers && o.choice.cue)));
    if let Some(c) = replaced {
        println!("  Saved cuts replaced: {}", saved::summary(c, Local::now()));
    } else if let Some(hint) = hint {
        println!("  {hint}");
    }

    if o.skips {
        skip_warnings(&a);
    }
    if o.print_only {
        return Ok(());
    }
    let mut choice = o.choice;
    // A new marker list counts before the CUE sheet, so its saved cuts would be lost.
    if choice.markers && !o.force && !paths.markers.exists() && unused.is_some_and(|c| !c.from_markers) {
        println!("  not written, it would replace your saved cuts: {} (--force writes it)", paths.markers.display());
        choice.markers = false;
    }
    // A marker list that did not give the saved cuts stays, also with --force.
    if choice.markers && used.is_some_and(|c| !c.from_markers) && saved::has_marker_list(path) {
        println!("  skipped, not the source of the saved cuts: {}", paths.markers.display());
        choice.markers = false;
    }
    for (flag, p) in [(&mut choice.cue, &paths.cue), (&mut choice.llc, &paths.llc), (&mut choice.markers, &paths.markers)] {
        if *flag && p.exists() && !o.force {
            println!("  skipped, exists already (--force overwrites): {}", p.display());
            *flag = false;
        }
    }
    let name = release.map(|r| r.album.clone()).or_else(|| used.and_then(|c| c.album.clone())).unwrap_or(stem);
    for w in export::write_sidecars(path, &name, &slices, choice)? {
        println!("  written: {}", w.display());
    }
    if !o.print_only {
        // The run writes the titles file only if it is new or gives other titles.
        let titles: Vec<String> = slices.iter().map(|s| s.title.clone()).collect();
        let changed = !paths.names.exists() || std::fs::read_to_string(&paths.names).map(|t| export::parse_track_names(&t) != titles).unwrap_or(true);
        if changed && !o.force && names_after(&paths.names, slices.len()) {
            println!("  skipped, holds more names than tracks (--force overwrites): {}", paths.names.display());
        } else if changed {
            export::write_track_names(&paths.names, &titles)?;
            println!("  written: {}", paths.names.display());
        }
    }
    if let Some(dir) = &o.split {
        let dir = if dir.is_relative() { path.parent().unwrap_or(Path::new(".")).join(dir) } else { dir.clone() };
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for (i, s) in slices.iter().enumerate() {
            let tags = slice_tags[i].as_ref();
            let out = dir.join(export::named_slice(i, s, tags, &o.format.ext(Some(path))));
            if out.exists() && !o.force {
                println!("  skipped, exists already: {}", out.display());
                continue;
            }
            export::write_slice(&a, s, i + 1, slices.len(), o.format, 0.01, tags, &out, &[])?;
            println!("  written: {}", out.display());
        }
    }
    Ok(())
}

/// Lists suspected skips; the cut list and the files stay as they are.
fn skip_warnings(a: &audio::AudioData) {
    let found = crate::faults::find_faults(a, &|_| {});
    if found.is_empty() {
        println!("  Skips: none found");
        return;
    }
    println!("  WARNING: {} possible skip{} - check by ear (open the recording in the window):", found.len(), if found.len() == 1 { "" } else { "s" });
    for f in &found {
        match f.kind {
            crate::faults::Kind::Repeat { lag } => {
                let times = (f.len() / lag.max(1e-9)).round() as u32 + 1;
                println!(
                    "    {}  a piece of {:.3} s plays {} times ({:.0} % alike) - leave out {} to {}",
                    fmt_time(f.start),
                    lag,
                    times,
                    f.score * 100.0,
                    fmt_time(f.start),
                    fmt_time(f.end)
                );
            }
            crate::faults::Kind::Thump { db } => println!(
                "    {}  a thump {:.0} dB above the music ({:.0} ms): the needle knocked, e.g. a jump forward - listen whether music is missing",
                fmt_time(f.start),
                db,
                f.len() * 1000.0
            ),
            crate::faults::Kind::Manual => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    #[test]
    fn demo_side_end_to_end() {
        let dir = crate::test_dir::folder("test");
        let wav = dir.join("The Testers - Demo.wav");
        let a = audio::demo();
        let spec = hound::WavSpec { channels: 2, sample_rate: a.rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&wav, spec).unwrap();
        for v in a.samples.iter() {
            w.write_sample((v * 32767.0) as i16).unwrap();
        }
        w.finalize().unwrap();

        let Mode::Cli(o) = parse(vec![wav.display().to_string()]).unwrap() else { panic!("expected CLI mode") };
        assert_eq!(run(o), 0);
        let cue = std::fs::read_to_string(dir.join("The Testers - Demo.cue")).unwrap();
        assert_eq!(cue.matches("TRACK ").count(), 5, "{cue}");
        assert!(cue.contains("PERFORMER \"The Testers\""));
        // Default output: CUE file and RX marker list, no LosslessCut project.
        assert!(!dir.join("The Testers - Demo-proj.llc").exists());
        let rx = export::parse_rx_markers(&std::fs::read_to_string(dir.join("The Testers - Demo.txt")).unwrap()).unwrap();
        assert_eq!(rx.len(), 5);
        let Mode::Cli(o) = parse(vec![wav.display().to_string(), "--llc".into()]).unwrap() else { panic!() };
        assert_eq!(run(o), 0);
        let llc = std::fs::read_to_string(dir.join("The Testers - Demo-proj.llc")).unwrap();
        assert_eq!(llc.matches("\"start\"").count(), 5);
        // A second run must not replace the files without --force.
        let before = std::fs::metadata(dir.join("The Testers - Demo.cue")).unwrap().modified().unwrap();
        let Mode::Cli(o) = parse(vec![dir.display().to_string(), "--markers".into()]).unwrap() else { panic!() };
        assert_eq!(run(o), 0);
        assert_eq!(std::fs::metadata(dir.join("The Testers - Demo.cue")).unwrap().modified().unwrap(), before);
        // The marker list now exists and is used as reference.
        let Mode::Cli(o) = parse(vec![wav.display().to_string(), "--print".into()]).unwrap() else { panic!() };
        assert_eq!(run(o), 0);
        // Track names from a file: they land in the CUE sheet and the slice file names.
        let names = dir.join("names.txt");
        std::fs::write(&names, "01. First One\nSecond One\n3) Third One\nFourth One\n5. Fifth One\n").unwrap();
        let split = dir.join("slices");
        let args = vec![wav.display().to_string(), "--names".into(), names.display().to_string(), "--split".into(), split.display().to_string(), "--force".into()];
        let Mode::Cli(o) = parse(args).unwrap() else { panic!() };
        assert_eq!(run(o), 0);
        let cue = std::fs::read_to_string(dir.join("The Testers - Demo.cue")).unwrap();
        assert!(cue.contains("TITLE \"First One\""), "{cue}");
        assert!(cue.contains("TITLE \"Fifth One\""), "{cue}");
        assert!(split.join("03 - Third One.flac").exists());
        let written = std::fs::read_to_string(dir.join("The Testers - Demo-tracks.txt")).unwrap();
        assert_eq!(written, "First One\r\nSecond One\r\nThird One\r\nFourth One\r\nFifth One\r\n");
        // Without --names the list beside the side is read.
        std::fs::remove_file(&names).unwrap();
        let Mode::Cli(o) = parse(vec![wav.display().to_string(), "--print".into()]).unwrap() else { panic!() };
        assert_eq!(run(o), 0);
        // A names file with fewer lines than tracks: the rest keeps "Track NN".
        std::fs::write(&paths_placeholder(&dir), "Only One\n").unwrap();
        let Mode::Cli(o) = parse(vec![wav.display().to_string(), "--print".into()]).unwrap() else { panic!() };
        assert_eq!(run(o), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn paths_placeholder(dir: &Path) -> PathBuf {
        dir.join("The Testers - Demo-tracks.txt")
    }

    /// A new empty folder for one test.
    fn folder(name: &str) -> PathBuf {
        let dir = crate::test_dir::folder(&format!("cli-{name}"));
        dir
    }

    fn write_demo(wav: &Path) {
        let a = audio::demo();
        let spec = hound::WavSpec { channels: 2, sample_rate: a.rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(wav, spec).unwrap();
        for v in a.samples.iter() {
            w.write_sample((v * 32767.0) as i16).unwrap();
        }
        w.finalize().unwrap();
    }

    /// Runs the command line on `inputs` and then `options`.
    fn cli(inputs: &[&Path], options: &[&str]) -> i32 {
        let args = inputs.iter().map(|p| p.display().to_string()).chain(options.iter().map(|o| o.to_string()));
        let Mode::Cli(o) = parse(args.collect()).unwrap() else { panic!("expected CLI mode") };
        run(o)
    }

    /// Two tracks that the detection does not find in the demo side.
    const HAND: [(f64, f64); 2] = [(1.5, 20.25), (22.5, 41.75)];

    fn write_markers(wav: &Path, regions: &[(f64, f64)]) {
        std::fs::write(wav.with_extension("txt"), export::rx_marker_text(regions)).unwrap();
    }

    fn found_cuts(regions: &[(f64, f64)]) -> Found {
        Found::Cuts(saved::SavedCuts {
            regions: regions.to_vec(),
            album: None,
            titles: Vec::new(),
            from_markers: true,
            modified: Some(Local.with_ymd_and_hms(2026, 12, 24, 12, 0, 0).unwrap().into()),
        })
    }

    fn christmas() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 24, 18, 0, 0).unwrap()
    }

    #[test]
    fn saved_cuts_are_named_but_not_used() {
        let regions = [(0.0, 10.0), (12.0, 20.0), (22.0, 30.0), (32.0, 40.0), (42.0, 50.0)];
        let other = [(0.0, 10.0), (12.0, 20.0), (22.0, 30.0), (32.0, 40.0), (43.0, 50.0)];
        let hint = "Saved cuts not used: 5 tracks, Dec 24 (--use-saved takes them)".to_string();
        assert_eq!(saved_choice(&found_cuts(&other), &regions, false, christmas()), Ok((None, Some(hint))));
        assert_eq!(saved_choice(&found_cuts(&regions), &regions, false, christmas()), Ok((None, None)));
        for found in [Found::None, Found::Misfit, Found::Unreadable] {
            assert_eq!(saved_choice(&found, &regions, false, christmas()), Ok((None, None)));
        }
        assert_eq!(saved_choice(&found_cuts(&other), &regions, true, christmas()), Ok((Some(other.to_vec()), None)));
    }

    #[test]
    fn use_saved_says_why_it_cannot() {
        let why = |found| saved_choice(&found, &HAND, true, christmas()).unwrap_err();
        assert_eq!(why(Found::None), "No saved cuts beside the recording");
        assert_eq!(why(Found::Misfit), "Saved cuts don't fit this recording");
        assert_eq!(why(Found::Unreadable), "Can't read saved cuts");
    }

    #[test]
    fn the_rounding_of_a_cue_sheet_gives_no_hint() {
        let dir = folder("rounding");
        let wav = dir.join("Side.wav");
        // Each time lies just below the next CD frame, so the sheet rounds it down the most.
        let t = |frames: u32| (f64::from(frames) + 0.99) / 75.0;
        for regions in [[(t(75), t(750)), (t(900), t(1500))], [(t(75), t(750)), (t(750), t(1500))]] {
            let slices: Vec<Slice> = regions.iter().map(|r| Slice { start: r.0, end: r.1, title: "T".into() }).collect();
            let cue_only = SidecarChoice { cue: true, llc: false, markers: false };
            export::write_sidecars(&wav, "A - B", &slices, cue_only).unwrap();
            let found = saved::read(&wav, 30.0, regions[1].1);
            assert!(matches!(found, Found::Cuts(_)), "{found:?}");
            assert_eq!(saved_choice(&found, &regions, false, christmas()), Ok((None, None)));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn use_saved_splits_at_the_saved_cuts() {
        let dir = folder("split");
        let wav = dir.join("The Testers - Demo.wav");
        write_demo(&wav);
        write_markers(&wav, &HAND);
        assert_eq!(cli(&[&wav], &["--use-saved", "--split", "out"]), 0);
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join("out")).unwrap().map(|e| e.unwrap().path()).collect();
        files.sort();
        assert_eq!(files.len(), 2, "{files:?}");
        for (file, region) in files.iter().zip(HAND) {
            let length = audio::load(file).unwrap().duration();
            assert!((length - (region.1 - region.0)).abs() <= 0.02, "{length} for {region:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_side_without_saved_cuts_does_not_stop_the_next() {
        let dir = folder("next");
        let (first, second) = (dir.join("A.wav"), dir.join("B.wav"));
        write_demo(&first);
        write_demo(&second);
        write_markers(&second, &HAND);
        assert_eq!(cli(&[&first, &second], &["--use-saved", "--split", "out"]), 1);
        assert_eq!(std::fs::read_dir(dir.join("out")).unwrap().count(), 2);
        // The failed side gets no files.
        assert!(!first.with_extension("cue").exists() && !first.with_extension("txt").exists());
        assert!(second.with_extension("cue").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn use_saved_with_force_keeps_the_times() {
        let dir = folder("force");
        let wav = dir.join("The Testers - Demo.wav");
        write_demo(&wav);
        // The marker list is exact, so it stays the same byte for byte.
        let regions = [(1.23456789, 20.00000001), (20.00000001, 41.987654)];
        write_markers(&wav, &regions);
        let markers = std::fs::read(wav.with_extension("txt")).unwrap();
        assert_eq!(cli(&[&wav], &["--use-saved", "--force", "--tracks", "4", "--post-roll", "3"]), 0);
        assert_eq!(std::fs::read(wav.with_extension("txt")).unwrap(), markers);
        let sheet = export::parse_cue(&std::fs::read_to_string(wav.with_extension("cue")).unwrap()).unwrap();
        let starts: Vec<f64> = sheet.regions.iter().map(|r| r.0).collect();
        assert_eq!(starts.len(), 2);
        for (got, want) in starts.iter().zip(regions) {
            assert!((got - want.0).abs() <= 1.0 / 75.0, "{starts:?}");
        }
        // A CUE sheet alone: a second run reads and writes the same frames.
        std::fs::remove_file(wav.with_extension("txt")).unwrap();
        let cue = std::fs::read(wav.with_extension("cue")).unwrap();
        for _ in 0..2 {
            assert_eq!(cli(&[&wav], &["--use-saved", "--force", "--cue"]), 0);
            assert_eq!(std::fs::read(wav.with_extension("cue")).unwrap(), cue);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn use_saved_takes_titles_and_album_from_the_cue_sheet() {
        let dir = folder("titles");
        let wav = dir.join("Side A.wav");
        write_demo(&wav);
        // The second track has no title.
        let text = "PERFORMER \"The Testers\"\nTITLE \"Demo\"\nFILE \"Side A.wav\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"Opener\"\n    INDEX 01 00:01:00\n  TRACK 02 AUDIO\n    INDEX 01 00:22:00\n";
        std::fs::write(wav.with_extension("cue"), text).unwrap();
        let names = dir.join("Side A-tracks.txt");
        let cue = || std::fs::read_to_string(wav.with_extension("cue")).unwrap();
        assert_eq!(cli(&[&wav], &["--use-saved", "--force"]), 0);
        assert_eq!(std::fs::read_to_string(&names).unwrap(), "Opener\r\nTrack 02\r\n");
        assert!(cue().contains("PERFORMER \"The Testers\"") && cue().contains("TITLE \"Demo\""), "{}", cue());
        // The titles file comes before the CUE sheet.
        std::fs::write(&names, "From File\n").unwrap();
        std::fs::write(wav.with_extension("cue"), text).unwrap();
        assert_eq!(cli(&[&wav], &["--use-saved", "--force"]), 0);
        assert!(cue().contains("TITLE \"From File\"") && !cue().contains("Opener"), "{}", cue());
        // Without --use-saved, the album comes from the file name, as before.
        assert_eq!(cli(&[&wav], &["--force"]), 0);
        assert!(cue().contains("TITLE \"Side A\"") && !cue().contains("PERFORMER"), "{}", cue());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The variable that gives `child_run` its command line, one argument per line.
    const CHILD_ARGS: &str = "VINYL_SLICER_TEST_ARGS";

    /// Does nothing on its own. `output` starts it in a process of its own.
    #[test]
    fn child_run() {
        let Ok(args) = std::env::var(CHILD_ARGS) else { return };
        let Mode::Cli(o) = parse(args.lines().map(str::to_string).collect()).unwrap() else { panic!("expected CLI mode") };
        println!("exit {}", run(o));
    }

    /// The console output (standard output and error) of a run on `wav` with `options`.
    fn output(wav: &Path, options: &[&str]) -> String {
        let args: Vec<String> = std::iter::once(wav.display().to_string()).chain(options.iter().map(|o| o.to_string())).collect();
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "cli::tests::child_run", "--nocapture"])
            .env(CHILD_ARGS, args.join("\n"))
            .output()
            .unwrap();
        String::from_utf8_lossy(&run.stdout).into_owned() + &String::from_utf8_lossy(&run.stderr)
    }

    /// A CUE sheet beside `wav` with the hand-made cuts, and no marker list.
    fn write_sheet(wav: &Path) {
        let slices: Vec<Slice> = HAND.iter().map(|r| Slice { start: r.0, end: r.1, title: "T".into() }).collect();
        export::write_sidecars(wav, "A - B", &slices, SidecarChoice { cue: true, llc: false, markers: false }).unwrap();
    }

    const NOT_WRITTEN: &str = "not written, it would replace your saved cuts: ";
    const NOT_THE_SOURCE: &str = "skipped, not the source of the saved cuts: ";
    const HINT: &str = "Saved cuts not used: ";
    const DAMAGED: &str = "Marker file version: 1\r\nTime format: Time\r\nRegion 1\tsoon\t\t\r\n";

    #[test]
    fn a_normal_run_keeps_the_cuts_of_a_cue_sheet() {
        let dir = folder("keep-sheet");
        let wav = dir.join("Side.wav");
        write_demo(&wav);
        write_sheet(&wav);
        let markers = wav.with_extension("txt");
        for options in [&[][..], &["--markers"]] {
            let out = output(&wav, options);
            let line = format!("  {NOT_WRITTEN}{} (--force writes it)", markers.display());
            assert!(out.contains(&line) && out.contains("exit 0"), "{out}");
            assert!(!markers.exists());
        }
        assert_eq!(cli(&[&wav], &["--use-saved", "--split", "out"]), 0);
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join("out")).unwrap().map(|e| e.unwrap().path()).collect();
        files.sort();
        assert_eq!(files.len(), 2, "{files:?}");
        // The last track of a CUE sheet ends with the music, so only the first length is known.
        let length = audio::load(&files[0]).unwrap().duration();
        assert!((length - (HAND[0].1 - HAND[0].0)).abs() <= 0.02, "{length}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_normal_run_writes_the_marker_list_when_nothing_is_lost() {
        let dir = folder("same-sheet");
        let wav = dir.join("Side.wav");
        write_demo(&wav);
        let markers = wav.with_extension("txt");
        // The sheet holds the detected cuts.
        assert_eq!(cli(&[&wav], &["--cue"]), 0);
        let out = output(&wav, &[]);
        assert!(markers.exists() && !out.contains(NOT_WRITTEN), "{out}");
        // With --force, the run replaces other cuts too.
        std::fs::remove_file(&markers).unwrap();
        write_sheet(&wav);
        let out = output(&wav, &["--force"]);
        assert!(markers.exists() && !out.contains(NOT_WRITTEN), "{out}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn use_saved_with_force_keeps_a_marker_list_that_it_did_not_read() {
        let dir = folder("not-source");
        let wav = dir.join("Side.wav");
        write_demo(&wav);
        let markers = wav.with_extension("txt");
        let too_long = export::rx_marker_text(&[(1.0, 5000.0)]);
        for text in [DAMAGED, too_long.as_str()] {
            write_sheet(&wav);
            std::fs::write(&markers, text).unwrap();
            for options in [&["--use-saved"][..], &["--use-saved", "--force"]] {
                let out = output(&wav, options);
                assert!(out.contains(&format!("  {NOT_THE_SOURCE}{}", markers.display())) && out.contains("exit 0"), "{out}");
                assert!(!out.contains(&format!("(--force overwrites): {}", markers.display())), "{out}");
                assert_eq!(std::fs::read_to_string(&markers).unwrap(), text);
            }
        }
        // Notes are no marker list, so --force replaces them as before.
        write_sheet(&wav);
        std::fs::write(&markers, "bought in Leipzig").unwrap();
        let out = output(&wav, &["--use-saved", "--force"]);
        assert!(!out.contains(NOT_THE_SOURCE), "{out}");
        assert_eq!(export::parse_rx_markers(&std::fs::read_to_string(&markers).unwrap()).unwrap().len(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_hint_when_the_run_replaces_the_source() {
        let dir = folder("hint");
        let wav = dir.join("Side.wav");
        write_demo(&wav);
        let hinted = |options: &[&str]| {
            let out = output(&wav, options);
            assert!(out.contains("exit 0"), "{out}");
            out.contains(HINT)
        };
        write_markers(&wav, &HAND);
        assert!(hinted(&[]));
        assert!(hinted(&["--force", "--print"]));
        assert!(hinted(&["--force", "--cue"]));
        assert!(!hinted(&["--force", "--markers"]));
        std::fs::remove_file(wav.with_extension("txt")).unwrap();
        write_sheet(&wav);
        assert!(hinted(&["--force", "--llc"]));
        assert!(!hinted(&["--force", "--cue"]));
        // A new marker list counts before the CUE sheet.
        write_sheet(&wav);
        assert!(!wav.with_extension("txt").exists());
        assert!(!hinted(&["--force", "--markers"]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn use_saved_says_why_the_marker_list_is_passed_over() {
        let dir = folder("damaged");
        let wav = dir.join("Side.wav");
        write_demo(&wav);
        std::fs::write(wav.with_extension("txt"), DAMAGED).unwrap();
        let warning = "Warning: marker list not readable: Can't read the time: Region 1";
        let out = output(&wav, &["--use-saved", "--print"]);
        assert!(out.contains(warning) && out.contains("ERROR: Can't read saved cuts") && out.contains("exit 1"), "{out}");
        write_sheet(&wav);
        let out = output(&wav, &["--use-saved", "--print"]);
        assert!(out.matches(warning).count() == 1 && out.contains("exit 0"), "{out}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn discogs_lines_do_not_advise_tracks_for_saved_cuts() {
        assert_eq!(discogs_lines("side A", 5, 4, false), ["Discogs side A: 5 tracks, detected 4", "Warning: track count differs - try --tracks 5"]);
        assert_eq!(discogs_lines("side A", 5, 4, true), ["Discogs side A: 5 tracks, 4 saved", "Warning: track count differs"]);
        assert_eq!(discogs_lines("all tracks", 2, 2, true), ["Discogs all tracks: 2 tracks, 2 saved"]);
    }

    #[test]
    fn a_placeholder_line_does_not_hide_a_title_of_the_cue_sheet() {
        let dir = folder("placeholders");
        let wav = dir.join("Side.wav");
        write_demo(&wav);
        let sheet = "TITLE \"Demo\"\nFILE \"Side.wav\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"One\"\n    INDEX 01 00:01:00\n  TRACK 02 AUDIO\n    TITLE \"Two\"\n    INDEX 01 00:22:00\n";
        std::fs::write(wav.with_extension("cue"), sheet).unwrap();
        let names = dir.join("Side-tracks.txt");
        let read = || std::fs::read_to_string(&names).unwrap();
        // A normal run names the detected tracks with placeholders.
        assert_eq!(cli(&[&wav], &[]), 0);
        assert!(read().starts_with("Track 01\r\nTrack 02\r\n"), "{}", read());
        let out = output(&wav, &["--use-saved", "--print"]);
        assert!(out.contains("exit 0") && !out.contains("track names taken"), "{out}");
        assert_eq!(cli(&[&wav], &["--use-saved"]), 0);
        assert_eq!(read(), "One\r\nTwo\r\n");
        // A real name wins. A placeholder or a missing line does not.
        for (file, want) in [("Real\nTrack 02\n", "Real\r\nTwo\r\n"), ("Real\n", "Real\r\nTwo\r\n"), ("Track 02\nReal\n", "Track 02\r\nReal\r\n")] {
            std::fs::write(&names, file).unwrap();
            assert_eq!(cli(&[&wav], &["--use-saved"]), 0);
            // The run leaves a file alone when it gives the same titles.
            assert_eq!(export::parse_track_names(&read()), export::parse_track_names(want), "{file:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_titles_file_with_more_names_than_tracks_stays() {
        let dir = folder("long-titles");
        let wav = dir.join("Side.wav");
        write_demo(&wav);
        write_markers(&wav, &HAND);
        let names = dir.join("Side-tracks.txt");
        let line = format!("  skipped, holds more names than tracks (--force overwrites): {}", names.display());
        // A normal run finds five tracks, the saved cuts have two.
        let seven = "One\nTwo\nThree\nFour\nFive\nSix\nSeven\n";
        // A name in Windows-1252 counts too.
        let ansi = b"One\nTwo\nThree\nFour\nFive\nGr\xFCn\n";
        for (text, options) in [(seven.as_bytes(), &[][..]), (seven.as_bytes(), &["--use-saved"]), (ansi, &[]), (ansi, &["--use-saved"])] {
            std::fs::write(&names, text).unwrap();
            let out = output(&wav, options);
            assert!(out.contains(&line) && out.contains("exit 0"), "{out}");
            assert!(!out.contains(&format!("written: {}", names.display())), "{out}");
            assert_eq!(std::fs::read(&names).unwrap(), text);
        }
        // As many names as tracks, or --force: the file gets the titles of the run.
        std::fs::write(&names, "01. One\nTwo\nThree\nFour\nFive\n").unwrap();
        assert!(!output(&wav, &[]).contains("holds more names"));
        std::fs::write(&names, seven).unwrap();
        let out = output(&wav, &["--use-saved", "--force"]);
        assert!(!out.contains("holds more names"), "{out}");
        assert_eq!(std::fs::read_to_string(&names).unwrap(), "One\r\nTwo\r\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn force_says_which_saved_cuts_it_replaces() {
        let dir = folder("replaced");
        let wav = dir.join("Side.wav");
        write_demo(&wav);
        let today = Local::now().format("%b %-d");
        let line = format!("  Saved cuts replaced: 2 tracks, {today}");
        let told = |options: &[&str]| {
            let out = output(&wav, options);
            assert!(out.contains("exit 0"), "{out}");
            assert!(!(out.contains(HINT) && out.contains("Saved cuts replaced")), "{out}");
            out.lines().any(|l| l == line)
        };
        write_markers(&wav, &HAND);
        assert!(!told(&[]) && !told(&["--force", "--print"]) && !told(&["--force", "--cue"]));
        assert!(!told(&["--force", "--use-saved"]));
        assert!(told(&["--force", "--markers"]));
        // Now the list holds the found cuts, so nothing is lost.
        assert!(!told(&["--force"]));
        for options in [["--force", "--cue"], ["--force", "--markers"]] {
            let _ = std::fs::remove_file(wav.with_extension("txt"));
            write_sheet(&wav);
            assert!(told(&options), "{options:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
