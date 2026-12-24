//! The window's state and the operations on it: loading, detection, track boundaries,
//! Discogs and export. The window is drawn in `frame` (bars, strip, panel, dialogs),
//! `table` (track table) and `wave` (waveform workspace), with the
//! shared components of `crate::ui`.

mod cutbar;
mod dialogs;
mod frame;
mod info;
mod repairs;
mod save;
mod split;
mod table;
mod titles;
#[cfg(test)]
mod ui_tests;
mod updates;
mod wave;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Color32};

use crate::audio::{self, AudioData};
use crate::detect::{self, Analysis, Settings};
use crate::discogs;
use crate::export::{self, Format, Slice};
use crate::faults::{self, Fault};
use crate::history::History;
use crate::player::Player;
use crate::prefs;
use crate::saved::{self, SavedCuts};
use cutbar::CutBar;
use dialogs::{Dialog, SettingsDraft, System};
use frame::About;
use save::{Leave, Pending, Saved, Then};

const PEAK_BLOCK: usize = 256;
/// What to do about a typed time that cannot be read.
const TIME_FIX: &str = "Type a time like 3:21.85.";
/// How short moving a start or an end can make a track.
pub(crate) const MIN_TRACK_S: f64 = 0.2;
/// Times closer than this are one time.
const EXACT_S: f64 = 1e-6;

#[derive(Clone)]
pub struct Peaks {
    data: Vec<[f32; 2]>,
}

impl Peaks {
    fn build(a: &AudioData) -> Self {
        let ch = a.channels;
        let data = a
            .samples
            .chunks(PEAK_BLOCK * ch)
            .map(|block| {
                let mut lo = 0f32;
                let mut hi = 0f32;
                for v in block {
                    lo = lo.min(*v);
                    hi = hi.max(*v);
                }
                [lo, hi]
            })
            .collect();
        Self { data }
    }
}

#[derive(Clone)]
struct Loaded {
    audio: AudioData,
    peaks: Peaks,
    analysis: Analysis,
    spectro: Spectro,
}

/// The demo side, or the damaged one with its faults, analysed as after loading a file.
fn make_demo_side(damaged: bool) -> (Loaded, Vec<faults::Fault>) {
    let a = if damaged { damaged_demo() } else { audio::demo() };
    let spectro = Spectro::build(&a);
    let found = if damaged { faults::find_faults(&a, &|_| {}) } else { Vec::new() };
    (Loaded { peaks: Peaks::build(&a), analysis: detect::analyse(&a), spectro, audio: a }, found)
}

#[cfg(not(test))]
fn demo_side(damaged: bool) -> (Loaded, Vec<faults::Fault>) {
    make_demo_side(damaged)
}

/// Analysing a side takes seconds, so the tests share one of each. Nothing can change
/// them: every caller gets a copy.
#[cfg(test)]
fn demo_side(damaged: bool) -> (Loaded, Vec<faults::Fault>) {
    type Side = std::sync::LazyLock<(Loaded, Vec<faults::Fault>)>;
    static DEMO: Side = Side::new(|| make_demo_side(false));
    static DAMAGED: Side = Side::new(|| make_demo_side(true));
    if damaged { DAMAGED.clone() } else { DEMO.clone() }
}

/// In-place radix-2 fast Fourier transform (length must be a power of two).
pub(crate) fn fft_in_place(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    if n <= 1 || !n.is_power_of_two() {
        return;
    }
    // Bit-reversal permutation.
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = (i as u32).reverse_bits() >> (32 - bits);
        let j = j as usize;
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        let mut i = 0;
        while i < n {
            let mut cr = 1f32;
            let mut ci = 0f32;
            for k in 0..len / 2 {
                let ur = re[i + k];
                let ui = im[i + k];
                let vr = re[i + k + len / 2] * cr - im[i + k + len / 2] * ci;
                let vi = re[i + k + len / 2] * ci + im[i + k + len / 2] * cr;
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + len / 2] = ur - vr;
                im[i + k + len / 2] = ui - vi;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            i += len;
        }
        len <<= 1;
    }
}

/// A spectrogram over the whole side, shown together with the waveform:
/// one column per time slice, one row per frequency band, logarithmic in frequency
/// (30 Hz - 16 kHz) and in level, so hiss, crackle and the music body are all visible.
#[derive(Clone)]
struct Spectro {
    /// Columns (time) x rows (frequency); row 0 = highest frequency.
    cols: usize,
    rows: usize,
    db: Vec<f32>,
}

/// Number of rows (frequency bands, logarithmically spaced).
const SPEC_ROWS: usize = 128;
/// Seconds per spectrogram column.
const SPEC_HOP_S: f64 = 0.05;

impl Spectro {
    fn build(a: &AudioData) -> Self {
        let rate = a.rate as f64;
        let ch = a.channels.max(1);
        let hop = ((rate * SPEC_HOP_S).round() as usize).max(1);
        let cols = a.frames() / hop + 1;
        let rows = SPEC_ROWS;
        let f_min = 30.0f64;
        let f_max = (16_000.0f64).min(rate * 0.45);
        let band_of = move |f: f64| -> Option<usize> {
            if f < f_min || f > f_max {
                return None;
            }
            let x = (f / f_min).log2() / (f_max / f_min).log2();
            Some(((1.0 - x) * (rows - 1) as f64).round() as usize)
        };
        let mut db = vec![-100f32; cols * rows];
        // A power of two, so the fast Fourier transform can be used.
        let win_len = 2048usize.min(1usize << (hop * 4).max(2).ilog2());
        let hann: Vec<f32> = (0..win_len).map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / win_len as f64).cos()) as f32).collect();
        let mut re = vec![0f32; win_len];
        let mut im = vec![0f32; win_len];
        // Which output bins belong to which log-spaced band (prepared once).
        let mut band_bins: Vec<Vec<usize>> = vec![Vec::new(); rows];
        for k in 0..win_len / 2 {
            let f = k as f64 * rate / win_len as f64;
            if let Some(b) = band_of(f) {
                band_bins[b].push(k);
            }
        }
        let mut band_energy = vec![0f64; rows];
        let s = &a.samples;
        for c in 0..cols {
            let base = c * hop;
            if base + win_len > a.frames() {
                break;
            }
            // Windowed mono mix of this slice.
            for n in 0..win_len {
                let f = (base + n) * ch;
                let mut m = 0f32;
                for k in 0..ch {
                    m += s[f + k];
                }
                re[n] = m / ch as f32 * hann[n];
                im[n] = 0.0;
            }
            fft_in_place(&mut re, &mut im);
            band_energy.fill(0.0);
            for (b, bins) in band_bins.iter().enumerate() {
                if bins.is_empty() {
                    continue;
                }
                let mut e = 0f64;
                for &k in bins {
                    e += (re[k] * re[k] + im[k] * im[k]) as f64;
                }
                band_energy[b] = e / bins.len() as f64;
            }
            for (b, e) in band_energy.iter().enumerate() {
                if *e > 0.0 {
                    db[c * rows + b] = (10.0 * (e + 1e-12).log10()) as f32;
                }
            }
        }
        let max = db.iter().copied().fold(f32::MIN, f32::max).max(-40.0);
        for v in db.iter_mut() {
            *v -= max;
        }
        Self { cols, rows, db }
    }

    /// Colour of one cell: blue (quiet) -> cyan -> green -> yellow -> red (loud).
    fn color(v: f32) -> Color32 {
        let t = (1.0 + v / 80.0).clamp(0.0, 1.0);
        let (r, g, b) = if t < 0.25 {
            let k = t / 0.25;
            (10.0 + 10.0 * k, 20.0 + 100.0 * k, 90.0 + 120.0 * k)
        } else if t < 0.5 {
            let k = (t - 0.25) / 0.25;
            (20.0 + 20.0 * k, 120.0 + 110.0 * k, 210.0 - 100.0 * k)
        } else if t < 0.75 {
            let k = (t - 0.5) / 0.25;
            (40.0 + 200.0 * k, 230.0 - 40.0 * k, 110.0 - 60.0 * k)
        } else {
            let k = (t - 0.75) / 0.25;
            (240.0 + 15.0 * k, 190.0 - 110.0 * k, 50.0 - 20.0 * k)
        };
        Color32::from_rgb(r as u8, g as u8, b as u8)
    }
}

type LoadSlot = Arc<Mutex<Option<Result<Loaded, String>>>>;

#[derive(Clone, PartialEq)]
struct Cut {
    /// Where the next track starts.
    pos: f64,
    /// Where the pause found before it begins; `None` without one (hand-set cuts).
    pause: Option<f64>,
    confidence: f32,
    manual: bool,
}

impl Cut {
    /// Where the pause before the cut begins, never after the cut; the cut itself
    /// without one.
    fn gap_start(&self) -> f64 {
        self.pause.map_or(self.pos, |p| p.min(self.pos))
    }
}

/// Label of the history step made when the detection runs on its own because a
/// setting changed; such steps are coalesced, so one slider drag is one step.
const AUTO_DETECT: &str = "Split settings changed";

/// Everything Undo restores: the cut list with its titles, whether it was edited
/// by hand, and the detection settings and threshold that produced it.
#[derive(Clone, PartialEq)]
struct Doc {
    cuts: Vec<Cut>,
    end_overrides: BTreeMap<usize, f64>,
    side_start: f64,
    side_end: f64,
    detected_start: f64,
    titles: Vec<String>,
    album: String,
    edited: bool,
    from_saved: bool,
    own_gapless: Option<bool>,
    settings: Settings,
    applied: Settings,
    threshold_db: f32,
    /// The marked faults (skips) with their brackets and settings.
    faults: Vec<Fault>,
    /// The side of the release that titles the tracks, so that Undo keeps them in step.
    release_side: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Handle {
    /// Start marker of track i (0-based).
    Start(usize),
    /// End marker of track i (0-based).
    End(usize),
}

#[derive(Clone, Copy)]
enum Drag {
    Handle(Handle),
    Pan { view_start: f64, x: f32 },
    /// A bracket of fault `i`: its start, or its end when `end`.
    Bracket { i: usize, end: bool },
    /// Shift+drag in the waveform marks a new fault from `anchor` to `to`.
    NewFault { anchor: f64, to: f64 },
}

/// How far Left and Right move the playhead on the waveform, and with Shift.
const SEEK_S: f64 = 1.0;
const SEEK_FINE_S: f64 = 0.1;

/// A running export, shared with its thread. It keeps what it started with: another side
/// may be open by the time it ends.
#[derive(Default)]
struct ExportStatus {
    done: usize,
    total: usize,
    /// Set to stop the thread.
    cancel: Arc<AtomicBool>,
    /// The thread stopped early because of it.
    canceled: bool,
    error: Option<String>,
    /// What went wrong and what to do, when no track is to blame for `error`.
    what: Option<(&'static str, &'static str)>,
    finished: bool,
    /// The extension of the files, for the message at the end.
    ext: String,
    /// The name of the side, and which of the opened sides it is (`SlicerApp::side_no`).
    side: String,
    side_no: u64,
}

const NO_FOLDER: (&str, &str) = ("Can't write to the folder", "Choose another folder in Export, then export again.");

/// Ends the export however its thread ends.
struct ExportEnd {
    status: Arc<Mutex<ExportStatus>>,
    ctx: egui::Context,
}

impl Drop for ExportEnd {
    fn drop(&mut self) {
        let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
        if std::thread::panicking() {
            s.error = Some("The export broke off".into());
        }
        s.finished = true;
        self.ctx.request_repaint();
    }
}

/// A loaded Discogs release and the sides of it that this file holds.
struct DiscogsState {
    release: discogs::Release,
    /// "Artist – Title", and the year and labels under it.
    name: String,
    details: String,
    album: String,
    sides: Vec<(String, Vec<usize>)>,
    /// The sides in the file: "A", "A+B" or `discogs::ALL_SIDES`. `None` while the release
    /// is not used for this file.
    side: Option<String>,
}

type DiscogsSlot = Arc<Mutex<Option<Result<discogs::Release, discogs::Failure>>>>;

struct Shot {
    path: PathBuf,
    frame: u32,
    requested: bool,
    slot: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
}

/// What the window keeps about the keyboard focus from one frame to the next.
#[derive(Default)]
struct Focus {
    /// A text field had it when the frame before ended.
    typing: bool,
    /// The Esc of this frame ended typing, and does nothing else.
    ended_typing: bool,
    /// Where it was before a dialog or a menu opened.
    return_to: Option<egui::Id>,
    /// A dialog or a menu was open when the frame before ended.
    covered: bool,
    /// It goes back to `return_to` at the end of this frame.
    restore: bool,
    /// The dialog last drawn.
    dialog: Option<std::mem::Discriminant<Dialog>>,
    /// That dialog has yet to take the focus.
    take: bool,
    /// What had it when the frame before ended.
    last: Option<egui::Id>,
    /// The field that Enter has just ended: Tab goes on from there.
    place: Option<egui::Id>,
}

pub struct SlicerApp {
    audio: Option<Arc<AudioData>>,
    peaks: Option<Peaks>,
    analysis: Option<Analysis>,
    spectro: Option<Arc<Spectro>>,
    /// 0 = waveform only, 1 = spectrogram only; in between both are blended.
    spectro_mix: f32,
    settings: Settings,
    applied: Settings,
    /// The settings when the side was opened: what differs was changed for it.
    opened_settings: Settings,
    threshold_db: f32,
    side_start: f64,
    side_end: f64,
    /// Where the detection put the start of the first track; elsewhere it was set by hand.
    detected_start: f64,
    cuts: Vec<Cut>,
    /// Hand-moved end markers per track (track index -> time).
    end_overrides: std::collections::BTreeMap<usize, f64>,
    /// Every state of the cut list since the side was loaded (Undo / Redo).
    history: History<Doc>,
    titles: Vec<String>,
    album: String,
    edited: bool,
    /// The cuts are the saved ones, also after edits by hand.
    from_saved: bool,
    /// The person's "Pauses", while a saved file has chosen `settings.gapless`.
    own_gapless: Option<bool>,
    /// What the window says about the saved cuts of the side.
    cut_bar: Option<CutBar>,
    selected: Option<usize>,
    view_start: f64,
    view_len: f64,
    drag: Option<Drag>,
    /// For a dragged cut or bracket: its time and the pointer's when the button went down.
    drag_from: (f64, f64),
    /// The flag under the pointer: it is wider, and grabbed as wide as it shows.
    hovered_flag: Option<Handle>,
    player: Player,
    loading: Option<(String, LoadSlot)>,
    format: Format,
    /// The person's own format, while the program has chosen `format` for this side.
    own_format: Option<Format>,
    out_dir: Option<PathBuf>,
    sidecar: export::SidecarChoice,
    fades: bool,
    export_job: Option<Arc<Mutex<ExportStatus>>>,
    /// Lets a test hold the export thread after a track.
    #[cfg(test)]
    after_track: Option<Arc<dyn Fn(usize) + Send + Sync>>,
    /// The latest result, shown for a few seconds.
    toast: Option<frame::Toast>,
    /// What went wrong, until it is solved, dismissed or replaced.
    /// A stopped export behind a later problem, and the side it was of.
    export_held: Option<frame::Problem>,
    export_side: String,
    problem: Option<frame::Problem>,
    /// Whether the view is saved (never in a fresh window or for `--screenshot`).
    remember: bool,
    open_folds: BTreeSet<String>,
    shot: Option<Shot>,
    discogs_ref: String,
    discogs_job: Option<DiscogsSlot>,
    discogs: Option<DiscogsState>,
    /// Gets a release, on a thread of its own; tests and `--screenshot` have one that
    /// never goes on the network.
    fetch_release: fn(u64) -> Result<discogs::Release, discogs::Failure>,
    /// The releases asked for.
    #[cfg(test)]
    release_jobs: Vec<u64>,
    /// The names last read from the file beside the side.
    names_read: Vec<String>,
    /// The titles of the CUE sheet for the saved cuts of this side. Can be empty.
    cue_titles: Vec<String>,
    /// The starts and their confidence that detection found when the side opened.
    /// Saved cuts take their marks from here, also after a later split.
    found_starts: Vec<(f64, f32)>,
    /// No line of the titles file gave a name: `names_read` has its names from the CUE sheet.
    names_all_from_cue: bool,
    /// Whether that file is there: looked up when the side opens and when the window
    /// comes back, not while drawing.
    names_file_there: bool,
    /// The strip tool clicked in this frame, taken once the panel has been drawn.
    tool_clicked: Option<frame::Tool>,
    /// Current Discogs token and whether it lives in the user environment (removable here).
    token: Option<String>,
    token_in_user_env: bool,
    tag_opts: discogs::AlbumOptions,
    /// Write the Discogs tags into the FLAC slices and name them "NN - Artist - Title".
    discogs_tag: bool,
    /// Put the slices into "<Artist>\<Artist> - <Year> - <Album>" inside the target folder.
    album_folder: bool,
    /// ffmpeg for cutting without re-encoding (None = not found).
    ffmpeg: Option<PathBuf>,

    // Presentation state of the window (not saved, no effect on output).
    /// The "Level curve" checkbox of Split: curve, threshold and groove noise.
    level_on: bool,
    /// The tool whose panel is open.
    tool: Option<frame::Tool>,
    dialog: Option<Dialog>,
    /// A save or a leave that waits for the field being typed in.
    pending: Option<Pending>,
    /// What the files of the side hold.
    saved: Saved,
    /// How the files beside the side compare with `saved`.
    on_disk: save::OnDisk,
    /// The file opened last, also when that failed.
    opening: Option<PathBuf>,
    /// The files of this side that may be replaced without asking, each with the content
    /// this window knows.
    may_replace: BTreeMap<PathBuf, Vec<u8>>,
    /// "Fault list" in the Save menu.
    save_faults_too: bool,
    /// The window closes: no more questions.
    closing: bool,
    /// The file picker of "Open…"; tests have one that opens none.
    pick_side: fn() -> Option<PathBuf>,
    /// Screenshot review only: the Save menu opens by itself.
    open_save_menu: bool,
    /// What the latest step of a split slider started from and led to.
    split_gesture: Option<split::Gesture>,
    /// Why the fault list was not loaded or saved, shown in Repair too.
    fault_problem: Option<(String, String)>,
    meter: frame::Meter,
    /// Scroll the track table to this row once (selection made in the waveform).
    scroll_table_to: Option<usize>,
    /// What the track table showed in the frame before.
    table_view: table::TableView,
    /// Counts the sides opened, to tell whose export ends.
    side_no: u64,
    /// The person chose `out_dir`; otherwise it is the folder named after the side.
    out_dir_chosen: bool,
    /// The window closes once the canceled export has stopped.
    close_after_export: bool,
    settings_draft: Option<SettingsDraft>,
    focus: Focus,
    /// Where the waveform was drawn, for its stop of Tab in the next frame.
    wave_rect: egui::Rect,
    /// What could not be saved from the Settings dialog, and why.
    settings_error: Option<(String, String)>,
    system: System,
    /// The addresses a test would have opened.
    #[cfg(test)]
    opened: Vec<String>,
    /// Give the title field of the selected row keyboard focus once (screenshot review).
    focus_title_once: bool,
    /// Screenshot review only: egui paints keyboard focus only in a window that has the
    /// system focus, and the check window never has it. This pretends it has, so the
    /// focus outline and cursor can be inspected in a picture.
    emulate_focus: bool,

    /// Faults (skips) of this side: left out while playing (if wanted) and when exporting.
    faults: Vec<Fault>,
    /// The fault selected in the waveform or the list.
    selected_fault: Option<usize>,
    /// "Find skips" running: progress 0..1 and the result.
    fault_job: Option<repairs::FaultSlot>,
    /// Play as recorded: nothing is left out while listening. Export is not affected.
    bypass: bool,
    /// A fault being listened to (from 5 s before, or looped without it).
    audition: Option<repairs::Audition>,
    /// Scroll the fault list to this row once.
    scroll_fault_to: Option<usize>,
    /// Leave the marked faults out of FLAC / WAV exports.
    export_without_faults: bool,
    /// Check for updates: settings, the last answer and the running check.
    updates: updates::Updates,
}

/// The slider position asked for by VINYL_SLICER_SHOT_MIX; anything but 0 to 1 is ignored.
fn shot_mix(value: Option<&str>) -> Option<f32> {
    value?.trim().parse().ok().filter(|mix| (0.0..=1.0).contains(mix))
}

/// The demo side with damage for the pictures that explain how to repair a skip: at 0:50 the
/// needle jumps back one turn (1.8 s) twice, knocking as it lands, so that groove plays
/// three times; at 1:32.37 it knocks once (as when it jumps forward).
fn damaged_demo() -> audio::AudioData {
    let a = audio::demo();
    let (rate, ch) = (a.rate as usize, a.channels);
    let s = a.samples.as_slice();
    let (jump, lag) = (50 * rate, (1.8 * rate as f64).round() as usize);
    let mut out = Vec::with_capacity(s.len() + 2 * lag * ch);
    out.extend_from_slice(&s[..jump * ch]);
    for _ in 0..2 {
        out.extend_from_slice(&s[(jump - lag) * ch..jump * ch]);
    }
    out.extend_from_slice(&s[jump * ch..]);
    // A knock: one hard stroke down, then ringing at 95 Hz, gone within about 25 ms.
    let mut knock = |at: usize, amp: f32| {
        for k in 0..rate / 20 {
            let t = k as f64 / rate as f64;
            let v = -amp * ((-t / 0.006).exp() * (std::f64::consts::TAU * 95.0 * t + std::f64::consts::FRAC_PI_2).sin()) as f32;
            for c in 0..ch {
                out[(at + k) * ch + c] += v;
            }
        }
    };
    knock(jump, 0.35);
    knock(jump + lag, 0.35);
    knock(92 * rate + rate * 37 / 100, 4.5);
    audio::AudioData { samples: Arc::new(out), ..a }
}

impl SlicerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<PathBuf>, screenshot: Option<PathBuf>) -> Self {
        crate::ui::theme::apply(&cc.egui_ctx);

        let mut app = Self::fresh(screenshot);
        if app.shot.is_none() {
            app.restore_window();
        }
        if let Some(p) = open {
            app.leave(&cc.egui_ctx, Leave::Open(p));
        } else if app.shot.is_some() {
            app.screenshot_state(&cc.egui_ctx);
        }
        app
    }

    /// A window before anything is loaded.
    fn fresh(screenshot: Option<PathBuf>) -> Self {
        // Tests must not depend on this machine: no saved settings, token or ffmpeg.
        let isolated = cfg!(test);
        // The review picture never goes on the network, ignores saved update state and
        // shows no token of this machine.
        let review = screenshot.is_some();
        let offline = review || isolated;
        let system = if isolated { System::none() } else { System::real() };
        let (token, token_in_user_env) = if offline { (None, false) } else { (system.read_token)() };
        Self {
            audio: None,
            peaks: None,
            analysis: None,
            spectro: None,
            // The standard view (the middle of the Wave – Spectrum slider): the waveform blended with the
            // spectrogram; fade-outs show even on a noisy side.
            spectro_mix: 0.5,
            settings: Settings::default(),
            applied: Settings::default(),
            opened_settings: Settings::default(),
            threshold_db: -60.0,
            side_start: 0.0,
            side_end: 0.0,
            detected_start: 0.0,
            cuts: Vec::new(),
            end_overrides: Default::default(),
            history: History::new(),
            titles: Vec::new(),
            album: String::new(),
            edited: false,
            from_saved: false,
            own_gapless: None,
            cut_bar: None,
            selected: None,
            view_start: 0.0,
            view_len: 1.0,
            drag: None,
            drag_from: (0.0, 0.0),
            hovered_flag: None,
            player: Player::new(),
            loading: None,
            format: Format::Flac,
            own_format: None,
            out_dir: None,
            sidecar: export::SidecarChoice { cue: true, llc: false, markers: true },
            fades: true,
            export_job: None,
            #[cfg(test)]
            after_track: None,
            toast: None,
            export_held: None,
            export_side: String::new(),
            problem: None,
            remember: false,
            open_folds: BTreeSet::new(),
            discogs_ref: String::new(),
            discogs_job: None,
            discogs: None,
            fetch_release: if offline { |_| Err(discogs::Failure::Unreachable("offline".into())) } else { discogs::load },
            #[cfg(test)]
            release_jobs: Vec::new(),
            names_read: Vec::new(),
            cue_titles: Vec::new(),
            found_starts: Vec::new(),
            names_all_from_cue: false,
            names_file_there: false,
            tool_clicked: None,
            token,
            token_in_user_env,
            side_no: 0,
            out_dir_chosen: false,
            close_after_export: false,
            settings_draft: None,
            focus: Focus::default(),
            wave_rect: egui::Rect::ZERO,
            settings_error: None,
            system,
            #[cfg(test)]
            opened: Vec::new(),
            tag_opts: if offline { Default::default() } else { discogs::load_options() },
            discogs_tag: true,
            album_folder: false,
            // The review picture shows one that need not be there.
            ffmpeg: if review { Some("ffmpeg.exe".into()) } else if isolated { None } else { crate::ffmpeg::find() },
            shot: screenshot.map(|path| Shot {
                path,
                frame: 0,
                requested: false,
                slot: Arc::new(Mutex::new(None)),
            }),
            level_on: true,
            tool: Some(frame::Tool::Split),
            dialog: None,
            pending: None,
            saved: Default::default(),
            on_disk: Default::default(),
            opening: None,
            may_replace: Default::default(),
            save_faults_too: true,
            closing: false,
            pick_side: if isolated { || None } else { save::pick_file },
            open_save_menu: false,
            split_gesture: None,
            fault_problem: None,
            meter: Default::default(),
            scroll_table_to: None,
            table_view: Default::default(),
            focus_title_once: false,
            emulate_focus: false,
            faults: Vec::new(),
            selected_fault: None,
            fault_job: None,
            bypass: false,
            audition: None,
            scroll_fault_to: None,
            export_without_faults: true,
            updates: updates::Updates::new(offline),
        }
    }

    /// Takes the view as it was left, and saves it from now on.
    fn restore_window(&mut self) {
        let w = prefs::Window::load();
        self.spectro_mix = w.mix;
        self.open_folds = w.open_folds;
        self.remember = true;
    }

    /// Call when the person has changed something of the view that is remembered.
    fn save_window(&self) {
        if self.remember {
            prefs::Window { mix: self.spectro_mix, open_folds: self.open_folds.clone() }.save();
        }
    }

    /// The demo state that `--screenshot` captures. For design review,
    /// VINYL_SLICER_SHOT_STATE picks other states (comma separated: empty, loading,
    /// error, none, gap, detection, export, export-dialog, original, exporting,
    /// closing, settings, licenses, focus, titles, release, count, tags,
    /// info, changed, unsaved, replace, menu, fade, saved-cuts), VINYL_SLICER_SHOT_ZOOM an
    /// enlarged UI scale and VINYL_SLICER_SHOT_MIX the Wave to Spectrum slider (0 to 1); see docs/ui-code.md. Without them nothing changes.
    fn screenshot_state(&mut self, ctx: &egui::Context) {
        let states = std::env::var("VINYL_SLICER_SHOT_STATE").unwrap_or_default().to_ascii_lowercase();
        if let Some(z) = std::env::var("VINYL_SLICER_SHOT_ZOOM").ok().and_then(|z| z.trim().parse::<f32>().ok()) {
            ctx.set_zoom_factor(z.clamp(0.5, 3.0));
        }
        self.show_states(&states);
        // The toast about the side just set up would lie over the picture.
        if !states.contains("history") {
            self.toast = None;
        }
        // Last, so that it wins over what the states set. Nothing saves it.
        if let Some(mix) = shot_mix(std::env::var("VINYL_SLICER_SHOT_MIX").ok().as_deref()) {
            self.spectro_mix = mix;
        }
    }

    /// Sets up the demo side as the comma separated `states` ask.
    fn show_states(&mut self, states: &str) {
        let has = |s: &str| states.split(',').any(|x| x.trim() == s);
        if has("empty") {
            return;
        }
        if has("loading") {
            self.loading = Some(("Side A.flac".into(), Arc::new(Mutex::new(None))));
            return;
        }
        if has("error") {
            // What the decoder really says about a file that is no audio, without ffmpeg.
            let dir = std::env::temp_dir().join(format!("vinyl-slicer-shot-{}", std::process::id()));
            let path = dir.join("Side B.opus");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(&path, [0x55u8; 4096]);
            self.opening = Some(path.clone());
            if let Err(e) = audio::load_with(&path, |_| Err("ffmpeg not found".into())) {
                self.open_failed("Side B.opus", &e);
            }
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        let damaged = has("skip") || has("thump");
        let (loaded, found) = demo_side(damaged);
        self.set_loaded(loaded);
        self.settings.track_count = 5;
        self.redetect("Detected again");
        self.player.seek(41.3);
        if !has("none") {
            self.select_track(Some(2), false);
        }
        if has("saved-cuts") {
            self.show_demo_saved_cuts();
        }
        if has("gap") {
            // The timeline is zoomed onto the longest pause, with music on both
            // sides, so a picture can show the two flags and the shaded gap.
            let zoom = self.cuts.iter().enumerate().max_by(|(_, a), (_, b)| {
                (a.pos - a.gap_start()).partial_cmp(&(b.pos - b.gap_start())).unwrap_or(std::cmp::Ordering::Equal)
            }).map(|(i, cut)| (i, cut.gap_start(), cut.pos));
            if let Some((i, gap_start, pos)) = zoom {
                let pad = 7.0;
                self.show_range(gap_start - pad, pos + pad);
                self.player.seek((gap_start + pos) * 0.5);
                self.selected = Some(i + 1);
            }
        }
        if has("fade") {
            // The long fade-out of track 04 and the pause after it, with nothing on top:
            // the README shows it at three positions of the Wave to Spectrum slider.
            self.tool = None;
            self.selected = None;
            self.player.seek(0.0);
            self.show_range(118.0, 131.0);
        }
        if has("history") {
            // A moved start flag, taken back: a toast says so and both
            // steps of the top bar are available.
            let s = self.slices().get(2).map(|r| r.0).unwrap_or(41.3);
            self.set_start(2, Some(s + 0.4));
            self.edited = true;
            self.record("Start flag of track 03 moved");
            self.undo();
        }
        // A side that looks like a real one, with a made-up release (no network): the
        // pictures of the panels and dialogs. Its file is never read or written.
        let filled = ["titles", "tags", "info", "export-dialog", "settings", "unsaved"].into_iter().any(has);
        if filled {
            let name = "Nora Vale Quartet - Harbour Lights - Side A.flac";
            let path = std::env::temp_dir().join("vinyl-slicer-shot").join("Records").join(name);
            if let Some(a) = self.audio.as_mut().and_then(Arc::get_mut) {
                a.name = name.into();
                a.path = Some(path.clone());
            }
            self.out_dir = Some(path.with_extension(""));
            // `titles` shows what stands after `Load release`, with its titles not yet
            // written; the other states show a release that is saved.
            let just_loaded = has("titles");
            if just_loaded {
                self.history.reset(self.doc());
                self.mark_saved();
            }
            self.set_release(titles::demo_release(&[5, 4]));
            self.discogs_ref = "1234567".into();
            if !just_loaded {
                self.history.reset(self.doc());
                self.mark_saved();
            }
        }
        if has("export") || has("export-dialog") {
            self.dialog = Some(Dialog::Export);
        }
        if has("exporting") {
            let status = ExportStatus { done: 1, total: 5, ..Default::default() };
            self.export_job = Some(Arc::new(Mutex::new(status)));
        }
        if has("closing") {
            let status = ExportStatus { done: 1, total: 5, ..Default::default() };
            self.export_job = Some(Arc::new(Mutex::new(status)));
            self.dialog = Some(Dialog::CancelExport);
        }
        if has("settings") {
            self.dialog = Some(Dialog::Settings);
        }
        if has("licenses") {
            self.dialog = Some(Dialog::Licenses);
        }
        if has("focus") {
            self.focus_title_once = true;
            self.emulate_focus = true;
        }
        if has("faults") {
            // Repair: a skip (left out, selected) and a part only marked.
            self.faults = vec![
                Fault { start: 52.304, end: 54.104, kind: faults::Kind::Repeat { lag: 1.8 }, remove: true, xfade_ms: 10.0, score: 0.86 },
                Fault { start: 60.95, end: 61.32, kind: faults::Kind::Manual, remove: false, xfade_ms: 10.0, score: 0.0 },
            ];
            self.history.reset(self.doc());
            self.select_fault(Some(0), true);
            // Both parts in view.
            self.show_range(50.0, 63.0);
        }
        if has("titles") || has("tags") {
            self.tool = Some(frame::Tool::Titles);
        }
        if has("release") || has("count") {
            // A made-up release (no network): side A as long as the demo side, or with
            // "count" one track longer.
            self.set_release(titles::demo_release(&[if has("count") { 6 } else { 5 }, 4]));
            self.choose_release_side("A".into());
            self.history.reset(self.doc());
            self.discogs_ref = "1234567".into();
            self.tool = Some(frame::Tool::Titles);
        }
        if has("tags") {
            self.open_folds.insert(titles::OWN_TAGS.into());
            self.tag_opts.encoded_by = "A. Example".into();
        }
        if has("info") {
            self.tool = Some(frame::Tool::Info);
        }
        // After the panels of a filled-in side, so that the README can show it with Split.
        if has("detection") {
            self.tool = Some(frame::Tool::Split);
            self.level_on = true;
            self.spectro_mix = 0.5;
        }
        if damaged {
            // Explained in the README: what "Find skips" marked on a damaged demo side, in
            // a close-up of the waveform, the way the person checks it.
            self.faults = found;
            self.history.reset(self.doc());
            self.tool = Some(frame::Tool::Repair);
            self.spectro_mix = 0.0;
            let want_thump = has("thump");
            let i = self.faults.iter().position(|f| matches!(f.kind, faults::Kind::Thump { .. }) == want_thump);
            if let Some(i) = i {
                self.select_fault(Some(i), true);
                self.close_up(i);
                self.player.seek((self.faults[i].start - 0.2).max(0.0));
            }
        }
        if has("update") {
            // A newer version was found by the background check: the dot on Settings and
            // the open dialog with its release notes (no network).
            self.dialog = Some(Dialog::Settings);
            self.updates.prefs.last_check = 1_796_720_400; // 2026-12-08 09:00 UTC
            self.updates.found = Some(updates::demo_found());
        }
        if has("original") {
            // Export as Original with a fault left out; the file is never read.
            if let Some(a) = self.audio.as_mut().and_then(Arc::get_mut) {
                a.path = Some(std::env::temp_dir().join("vinyl-slicer-shot").join("Side A.flac"));
            }
            self.out_dir = Some(std::env::temp_dir().join("vinyl-slicer-shot").join("Side A"));
            self.faults = vec![Fault::manual(60.95, 61.32)];
            self.format = Format::Copy;
            self.dialog = Some(Dialog::Export);
        }
        if ["changed", "unsaved", "replace", "menu"].into_iter().any(has) {
            // The demo side as if it had a file, which is never read or written.
            if let Some(a) = self.audio.as_mut().and_then(Arc::get_mut).filter(|_| !filled) {
                a.path = Some(std::env::temp_dir().join("vinyl-slicer-shot").join("Side A.flac"));
            }
            self.mark_saved();
            if has("menu") {
                self.open_save_menu = true;
            } else {
                // A filled-in side keeps the tracks of its release.
                if !filled {
                    self.add_cut(41.3);
                }
                self.faults = vec![Fault::manual(60.95, 61.32)];
                self.record("Fault marked");
            }
            if has("unsaved") {
                self.dialog = Some(Dialog::Unsaved(Leave::Close));
            }
            if has("replace") {
                let files = vec!["Side A.cue".into(), "Side A.txt".into()];
                self.dialog = Some(Dialog::Replace { files, then: Then::Save(None) });
            }
        }
    }

    // ------------------------------------------------------------------ loading

    fn start_loading(&mut self, path: PathBuf) {
        self.opening = Some(path.clone());
        let slot: LoadSlot = Arc::new(Mutex::new(None));
        let out = slot.clone();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        std::thread::spawn(move || {
            let r = audio::load(&path).map(|audio| {
                let spectro = Spectro::build(&audio);
                Loaded { peaks: Peaks::build(&audio), analysis: detect::analyse(&audio), spectro, audio }
            });
            *out.lock().unwrap() = Some(r);
        });
        self.loading = Some((name, slot));
    }

    fn load_demo(&mut self) {
        let slot: LoadSlot = Arc::new(Mutex::new(None));
        let out = slot.clone();
        std::thread::spawn(move || {
            *out.lock().unwrap() = Some(Ok(demo_side(false).0));
        });
        self.loading = Some(("Demo".into(), slot));
    }

    /// `error` as `audio::load` gives it: what the built-in decoder found and, after a
    /// semicolon, what ffmpeg said (which can hold the whole path), or the advice to
    /// install it.
    fn open_failed(&mut self, name: &str, error: &str) {
        // The decoder's words for "no format of mine" help nobody: say what to do.
        let unknown = error.starts_with("Can't recognize") || error.starts_with("This audio format");
        let fix = match error.split_once("; ") {
            Some(_) if unknown => "The file may be damaged or not audio. Try another file.".to_string(),
            Some((found, _)) => format!("{found}. Try another file."),
            None if unknown => "This format needs ffmpeg, a free helper program.".to_string(),
            None => error.to_string(),
        };
        let (fix, cause) = match error.strip_prefix("Can't read the file") {
            Some(_) => ("Check that the file is there and not in use, then try again.".to_string(), error),
            None if fix == error => (fix, ""),
            None => (fix, error),
        };
        let needs_ffmpeg = self.opening.clone().filter(|_| unknown && !error.contains("; "));
        let p = self.report(About::Open, format!("Can't open {name}"), fix);
        p.cause = cause.into();
        p.needs_ffmpeg = needs_ffmpeg;
    }

    fn set_loaded(&mut self, l: Loaded) {
        // Another side ends what was about the one before: its dialogs and problems. The
        // settings are about none.
        self.dialog.take_if(|d| !d.is_about_no_side());
        // A drag still held belongs to it: the release does nothing to the new one.
        self.drag = None;
        self.problem.take_if(|p| {
            matches!(p.about, About::Open | About::Time | About::Repeat { .. } | About::Export | About::Save | About::Faults | About::Names | About::Release)
        });
        // A stopped export stays, and says which side it was of.
        let side = &self.export_side;
        for p in self.problem.iter_mut().chain(self.export_held.iter_mut()).filter(|p| p.about == About::ExportRun) {
            p.what = of_side(side, "export stopped");
        }
        // A search or a release still loading for the side before is dropped with it.
        self.discogs_job = None;
        self.names_read.clear();
        self.cue_titles.clear();
        self.names_all_from_cue = false;
        self.fault_job = None;
        self.scroll_fault_to = None;
        // How many tracks there are is true of one side only.
        self.settings.track_count = 0;
        // A side starts with the person's choice, not with that of a file.
        self.take_own_pauses();
        self.cut_bar = None;
        self.opened_settings = self.settings.clone();
        // The release is not used for the new side until `follow_release` or the person
        // chooses a side of it.
        let before = self.audio.as_ref().and_then(|a| a.path.clone());
        let used = self.discogs.as_mut().and_then(|d| d.side.take()).is_some();
        self.meter = Default::default();
        let a = Arc::new(l.audio);
        self.player.set_audio(a.samples.clone(), a.channels, a.rate);
        self.view_start = 0.0;
        self.view_len = a.duration().max(0.1);
        self.titles.clear();
        self.edited = false;
        self.selected = None;
        self.may_replace.clear();
        self.side_no += 1;
        self.out_dir_chosen = false;
        self.album = a
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Demo".into());
        self.out_dir = a.path.as_ref().map(|p| p.with_extension(""));
        // Lossy sources (MP3, AAC, Opus ...) are best cut without re-encoding. What is chosen
        // here is for this side only.
        if let Some(own) = self.own_format.take() {
            self.format = own;
        }
        let best = if is_lossy(a.path.as_deref()) && self.ffmpeg.is_some() {
            Format::Copy
        } else if self.format == Format::Copy && a.path.is_none() {
            Format::Flac
        } else {
            self.format
        };
        if best != self.format {
            self.own_format = Some(std::mem::replace(&mut self.format, best));
        }
        self.audio = Some(a);
        self.peaks = Some(l.peaks);
        self.analysis = Some(l.analysis);
        self.spectro = Some(Arc::new(l.spectro));
        self.redetect("Detected");
        self.load_saved_cuts();
        // The file's facts stand in the footer; this says what was found.
        let tracks = self.cuts.len() + 1;
        let (_, unsure, _) = self.track_counts();
        let mut names_read = 0;
        // Track names beside the side ("<name>-tracks.txt"), one per line.
        let names_path = self.audio.as_ref().and_then(|a| a.path.as_deref()).map(export::sidecars).map(|s| s.names);
        if let Some(p) = names_path {
            if let Ok(text) = std::fs::read_to_string(&p) {
                let names = export::parse_track_names(&text);
                if !names.is_empty() {
                    names_read = self.take_names(&names);
                    self.remember_names_file(&p, &text);
                }
            }
        }
        self.look_for_names_file();
        // Faults marked earlier for this side ("<name>-faults.txt").
        self.load_faults_beside();
        if self.from_saved {
            // The bar says what became of the tracks.
            let text = with_counts(String::new(), names_read, self.faults.len());
            self.toast = None;
            if !text.is_empty() {
                self.toast(text);
            }
        } else {
            self.toast(found_text(tracks, unsure, names_read, self.faults.len()));
        }
        // The history belongs to this side: the state as loaded is the first one.
        self.history.reset(self.doc());
        if used {
            self.follow_release(before.as_deref());
        }
        self.mark_saved();
    }

    /// Reads the cut lists beside the side just opened. Saved cuts that fit take the
    /// place of the detected ones. No file changes.
    fn load_saved_cuts(&mut self) {
        self.found_starts = self.cuts.iter().map(|c| (c.pos, c.confidence)).collect();
        let Some(a) = &self.audio else { return };
        let Some(path) = &a.path else { return };
        self.cut_bar = match saved::read(path, a.duration(), self.side_end) {
            saved::Found::None => None,
            saved::Found::Misfit => Some(CutBar::Misfit),
            saved::Found::Unreadable => Some(CutBar::Unreadable),
            saved::Found::Cuts(c) => {
                self.place_saved(&c);
                if let Some(album) = &c.album {
                    self.album.clone_from(album);
                }
                self.cue_titles.clone_from(&c.titles);
                Some(CutBar::Swap(c))
            }
        };
    }

    /// Takes the release on to the side just opened, if its file is named like the one
    /// before apart from the side and the release has that side: one step.
    fn follow_release(&mut self, before: Option<&Path>) {
        let after = self.audio.as_ref().and_then(|a| a.path.clone());
        let (Some(before), Some(after), Some(d)) = (before, after, &mut self.discogs) else { return };
        let split = |p: &Path| p.file_stem().and_then(|s| discogs::split_side(&s.to_string_lossy()));
        let (Some((_, was)), Some((side, name))) = (split(before), split(&after)) else { return };
        if before.parent() != after.parent() || was != name {
            return;
        }
        let Some(side) = discogs::known_side(&d.sides, &side) else { return };
        d.side = Some(side.clone());
        self.apply_discogs_titles();
        // The CUE sheet was saved for this side, so its "Artist - Album" stays. An album
        // that is only the file name is no name, so the release replaces it.
        if let Some(CutBar::Swap(SavedCuts { album: Some(album), .. })) = &self.cut_bar {
            if *album != self.file_stem() {
                self.album.clone_from(album);
            }
        }
        // The names file beside the side still wins.
        let n = self.names_read.len().min(self.titles.len());
        self.titles[..n].clone_from_slice(&self.names_read[..n]);
        let step = format!("Titles from {}", discogs::side_words(&side));
        self.record(step.clone());
        self.toast(step);
    }

    /// Puts the lines of the titles file over the titles and keeps them as `names_read`.
    /// Returns how many lines name their track.
    ///
    /// The titles of the CUE sheet go into the list first:
    /// - A line that is only the placeholder of its own track takes the CUE title.
    /// - Below the last line of a short file, the CUE titles go on.
    fn take_names(&mut self, lines: &[String]) -> usize {
        let cue = &self.cue_titles;
        let count = lines.len().max(cue.iter().rposition(|t| !t.is_empty()).map_or(0, |last| last + 1));
        let names: Vec<String> = (0..count)
            .map(|i| {
                let title = cue.get(i).filter(|t| !t.is_empty());
                match lines.get(i) {
                    Some(line) if *line != save::placeholder(i) => line.clone(),
                    line => title.or(line).cloned().unwrap_or_else(|| save::placeholder(i)),
                }
            })
            .collect();
        let placeholders = lines.iter().enumerate().all(|(i, line)| *line == save::placeholder(i));
        self.names_all_from_cue = placeholders && names != lines;
        let n = names.len().min(self.titles.len());
        self.titles[..n].clone_from_slice(&names[..n]);
        let named = lines.iter().zip(&self.titles).filter(|(line, title)| line == title).count();
        self.names_read = names;
        named
    }

    fn look_for_names_file(&mut self) {
        let path = self.audio.as_ref().and_then(|a| a.path.as_deref()).map(export::sidecars);
        self.names_file_there = path.is_some_and(|s| s.names.is_file());
    }

    /// Records a typed "Artist - Album" whose field went away before it was left.
    fn keep_typed_album(&mut self) {
        if self.history.current().is_some_and(|d| d.album != self.album) {
            self.record("Artist - Album changed");
        }
    }

    /// Whether a flag, a bracket or a new fault is being dragged: what changes the side
    /// meanwhile would move the wrong one, or go into the step of the drag.
    fn dragging(&self) -> bool {
        matches!(self.drag, Some(Drag::Handle(_) | Drag::Bracket { .. } | Drag::NewFault { .. }))
    }

    /// Whether what was found or loaded for this side waits in its slot: for the end of a
    /// drag, or until it is certain that no other side takes the place of this one.
    fn results_wait(&self) -> bool {
        self.dragging() || self.loading.is_some()
    }

    fn poll_jobs(&mut self) {
        let fetched = self.discogs_job.as_ref().filter(|_| !self.results_wait()).and_then(|slot| slot.lock().unwrap().take());
        if let Some(r) = fetched {
            self.discogs_job = None;
            match r {
                Ok(rel) => self.set_release(rel),
                Err(e) => self.release_not_loaded(e),
            }
        }
        // A side that arrives would take the one a question is about, or whose flag is
        // being dragged: it waits.
        let asked = self.dragging()
            || self.pending.is_some()
            || matches!(self.dialog, Some(Dialog::Unsaved(_) | Dialog::CancelExport | Dialog::Replace { then: Then::Save(_), .. }));
        let done = self.loading.as_ref().filter(|_| !asked).and_then(|(_, slot)| slot.lock().unwrap().take());
        if let Some(r) = done {
            let name = self.loading.take().map(|(name, _)| name).unwrap_or_default();
            match r {
                Ok(l) => self.set_loaded(l),
                Err(e) => self.open_failed(&name, &e),
            }
        }
    }

    /// Takes the result of an export that has ended, and goes on with a close that waited
    /// for it.
    fn poll_export(&mut self, ctx: &egui::Context) {
        if !self.export_job.as_ref().is_some_and(|j| j.lock().unwrap().finished) {
            return;
        }
        let Some(job) = self.export_job.take() else { return };
        let mut job = job.lock().unwrap();
        // Another side is open by now: the message says which one it is about.
        let side = (job.side_no != self.side_no).then(|| std::mem::take(&mut job.side));
        let said = |text: &str| match &side {
            Some(side) => of_side(side, text),
            None => {
                let mut c = text.chars();
                c.next().map(|first| first.to_uppercase().chain(c).collect()).unwrap_or_default()
            }
        };
        let mut failed = false;
        if job.canceled {
            self.toast(said("export canceled"));
        } else if let Some(cause) = job.error.take() {
            failed = true;
            let (what, fix) = job.what.unwrap_or(("Export stopped", frame::EXPORT_FIX));
            let what = match &side {
                Some(side) => of_side(side, "export stopped"),
                None => what.to_string(),
            };
            self.export_side = side.clone().unwrap_or_else(|| job.side.clone());
            self.report(About::ExportRun, what, fix).cause = cause;
        } else {
            self.solved(About::Export);
            self.solved(About::ExportRun);
            let files = if job.total == 1 { "file" } else { "files" };
            self.toast(said(&format!("exported, {} {} {files}", job.total, job.ext.to_ascii_uppercase())));
        }
        drop(job);
        if failed {
            // It is seen before the window goes: whatever was on the way to close is off.
            self.close_after_export = false;
            if matches!(
                self.dialog,
                Some(Dialog::CancelExport | Dialog::Unsaved(Leave::Close) | Dialog::Replace { then: Then::Save(Some(Leave::Close)), .. })
            ) {
                self.dialog = None;
            }
            self.pending.take_if(|p| matches!(p, Pending::Leave(Leave::Close) | Pending::Save(Some(Leave::Close))));
        } else if self.dialog == Some(Dialog::CancelExport) {
            // There is nothing left to cancel.
            self.dialog = None;
            self.leave(ctx, Leave::Close);
        } else if self.close_after_export {
            self.close_after_export = false;
            self.go(ctx, Leave::Close);
        }
    }

    /// Detects again when a detection setting changed, unless that would replace
    /// hand edits; then only "Split again" replaces them. (Undo brings replaced
    /// edits back, but they should not vanish behind a slider.)
    fn sync_detection(&mut self) {
        self.settle_detection(AUTO_DETECT);
    }

    /// The same, with the history step named `step`; steps of one name are coalesced
    /// until the history is sealed.
    fn settle_detection(&mut self, step: &str) {
        self.settle_detection_from(step, None);
    }

    /// The same, with the titles to go on from where they are not those of now.
    fn settle_detection_from(&mut self, step: &str, titled: Option<&split::Titled>) {
        if self.split_waits() && self.audio.is_some() && !self.edited {
            self.detect_again(titled);
            let doc = self.doc();
            self.history.coalesce(doc, step);
        }
    }

    /// Whether a split setting differs from those that the last split used. "Pauses" does
    /// not count, because it acts at once.
    pub(super) fn split_waits(&self) -> bool {
        let mut want = self.settings.clone();
        want.gapless = self.applied.gapless;
        want != self.applied
    }

    // ------------------------------------------------------------------ detection

    /// Finds the pauses again; `why` names the step in the history.
    fn redetect(&mut self, why: &str) {
        self.detect_again(None);
        self.record(why);
    }

    /// `titled`: see `settle_detection_from`.
    fn detect_again(&mut self, titled: Option<&split::Titled>) {
        self.take_own_pauses();
        let (Some(a), Some(an)) = (&self.audio, &self.analysis) else { return };
        let d = detect::detect(an, a.duration(), &self.settings);
        let (start, end, cuts) = detect::place(&d, a.duration(), &self.settings);
        let now = (std::mem::take(&mut self.titles), self.track_starts());
        let (old_titles, old_starts) = titled.cloned().unwrap_or(now);
        self.threshold_db = d.threshold_db;
        self.side_start = start;
        self.detected_start = start;
        self.side_end = end;
        self.cuts = cuts
            .iter()
            .map(|c| Cut { pos: c.pos, pause: (c.gap_start < c.pos).then_some(c.gap_start), confidence: c.confidence, manual: false })
            .collect();
        self.applied = self.settings.clone();
        self.edited = false;
        self.from_saved = false;
        self.selected = None;
        self.end_overrides.clear();
        self.retitle(&old_titles, &old_starts);
    }

    // ------------------------------------------------------------------ saved cuts

    /// Puts the saved cuts in the place of those there are, without a history step.
    ///
    /// Where a track ends exactly at the next start, there is no pause. The end then
    /// follows the next start.
    fn place_saved(&mut self, c: &SavedCuts) {
        /// An end this close to the next start touches it.
        const TOUCH_S: f64 = 0.02;
        /// A saved start this close to a found one is that start.
        const SAME_START_S: f64 = 0.02;
        let (Some(first), Some(last)) = (c.regions.first(), c.regions.last()) else { return };
        let old_starts = self.track_starts();
        let old_titles = std::mem::take(&mut self.titles);
        self.side_start = first.0;
        self.side_end = last.1;
        self.cuts.clear();
        self.end_overrides.clear();
        for (i, pair) in c.regions.windows(2).enumerate() {
            let (end, start) = (pair[0].1, pair[1].0);
            let paused = (end - start).abs() > EXACT_S;
            // A start that detection found is not set by hand, so "Check start" stays on it.
            let found = self.found_starts.iter().find(|f| (f.0 - start).abs() <= SAME_START_S + EXACT_S);
            let confidence = found.map_or(1.0, |f| f.1);
            self.cuts.push(Cut { pos: start, pause: paused.then_some(end), confidence, manual: found.is_none() });
            if paused {
                self.end_overrides.insert(i, end);
            }
        }
        if c.regions.len() > 1 {
            let gapless = c.regions.windows(2).all(|pair| (pair[0].1 - pair[1].0).abs() <= TOUCH_S);
            // The person's choice is kept aside only where the file has another one.
            if gapless != self.settings.gapless {
                self.own_gapless.get_or_insert(self.settings.gapless);
                self.settings.gapless = gapless;
            }
        }
        // A track count does not apply to saved cuts, so no pause is missing.
        self.settings.track_count = 0;
        self.applied = self.settings.clone();
        self.edited = true;
        self.from_saved = true;
        self.selected = None;
        self.retitle(&old_titles, &old_starts);
        // The titles of the CUE sheet name the tracks that nothing else names.
        for (i, (title, saved)) in self.titles.iter_mut().zip(&c.titles).enumerate() {
            if !saved.is_empty() && *title == save::placeholder(i) {
                title.clone_from(saved);
            }
        }
    }

    /// "Use saved cuts": one step.
    fn use_saved_cuts(&mut self, c: SavedCuts) {
        self.keep_typed();
        self.place_saved(&c);
        self.record("Saved cuts used");
        self.cut_bar = Some(CutBar::Swap(c));
    }

    /// "Find cuts again": one step.
    fn find_cuts_again(&mut self) {
        self.keep_typed();
        self.redetect("Cuts found again");
    }

    /// Gives "Pauses" back to the person, if a saved file has chosen it.
    fn take_own_pauses(&mut self) {
        if let Some(gapless) = self.own_gapless.take() {
            self.settings.gapless = gapless;
        }
    }

    /// With "Keep", a saved end near the next start follows that start when it moves.
    /// A start that is back where the last step had it gets its saved end back.
    /// `k`: the index of the cut that moved.
    fn saved_end_follows(&mut self, k: usize) {
        if !self.from_saved || !self.settings.gapless {
            return;
        }
        let Some((pos, Some(pause))) = self.cuts.get(k).map(|c| (c.pos, c.pause)) else { return };
        let saved = |end: &f64| (end - pause).abs() < EXACT_S;
        let last = self.history.current().filter(|d| d.cuts.len() == self.cuts.len() && d.cuts[k].pos == pos);
        if let Some(step) = last {
            if let Some(&end) = step.end_overrides.get(&k).filter(|&end| saved(end)) {
                self.end_overrides.insert(k, end);
            }
        } else if self.end_overrides.get(&k).is_some_and(saved) {
            self.end_overrides.remove(&k);
        }
    }

    /// Whether track `i` starts in the pause before the next start, or less than
    /// `MIN_TRACK_S` before that pause. The start of the pause cannot end such a track.
    fn starts_in_pause(&self, i: usize) -> bool {
        let pause = self.cuts.get(i).and_then(|c| c.pause);
        pause.is_some_and(|p| p < self.track_starts()[i] + MIN_TRACK_S - EXACT_S)
    }

    /// Whether track `i` starts in the pause and its stored end is the next start.
    fn fills_pause(&self, i: usize) -> bool {
        self.starts_in_pause(i) && self.end_overrides.get(&i).is_some_and(|end| (end - self.cuts[i].pos).abs() < EXACT_S)
    }

    /// Where the pause after track `i` begins. A split in the pause has no pause of its
    /// own, so the cut after it knows the start.
    fn pause_after(&self, i: usize) -> Option<f64> {
        let split = (i..self.cuts.len()).find(|&k| self.cuts[k].pause.is_some() || !self.starts_in_pause(k + 1))?;
        self.cuts[split].pause
    }

    /// The end that "Leave out" stores for track `i`, if its automatic end is not right:
    /// - The next start, for a track that starts in the pause.
    /// - The saved end, for saved cuts.
    fn pause_end(&self, i: usize) -> Option<f64> {
        if self.starts_in_pause(i) {
            return Some(self.cuts[i].pos);
        }
        let start = self.track_starts()[i];
        self.pause_after(i).filter(|p| self.from_saved && *p >= start + MIN_TRACK_S - EXACT_S)
    }

    /// With "Leave out", stores the end of track `i` that a split or a join needs.
    fn restore_pause_end(&mut self, i: usize) {
        if self.settings.gapless {
            return;
        }
        if let Some(end) = self.pause_end(i) {
            self.end_overrides.entry(i).or_insert(end);
        }
    }

    /// After a change of "Pauses", the ends at a pause follow it. Ends moved by hand stay.
    fn follow_pauses(&mut self) {
        for i in 0..self.cuts.len() {
            if !self.settings.gapless {
                self.restore_pause_end(i);
            } else if let (Some(end), Some(stored)) = (self.pause_end(i), self.end_overrides.get(&i)) {
                if (stored - end).abs() < EXACT_S {
                    self.end_overrides.remove(&i);
                }
            }
        }
    }

    /// Where each track starts: the side start, then the cuts.
    fn track_starts(&self) -> Vec<f64> {
        std::iter::once(self.side_start).chain(self.cuts.iter().map(|c| c.pos)).collect()
    }

    /// The titles of a side that was split again, from those it had (`old`, with where
    /// their tracks started):
    /// - A title typed by hand (one that is no placeholder, release or names file title
    ///   in its place) goes to the track that starts at the same place. Where none does,
    ///   it keeps its number, unless the release or the names file names that track.
    /// - A names file that was read wins over the release, unless a release was loaded
    ///   after it.
    /// - Else the release names the tracks in their order, else they have placeholders.
    fn retitle(&mut self, old: &[String], starts: &[f64]) {
        /// Starts closer than this are the same place.
        const SAME_PLACE_S: f64 = 1.0;
        let release = self.release_titles();
        let file = &self.names_read;
        let in_use = old.iter().zip(file).any(|(t, f)| t == f);
        let replaced = old.iter().zip(&release).zip(file).any(|((t, r), f)| t == r && r != f);
        let file_wins = in_use && !replaced;
        let new_starts = self.track_starts();
        let mut titles: Vec<String> = (0..new_starts.len())
            .map(|i| file.get(i).filter(|_| file_wins).or(release.get(i)).cloned().unwrap_or_else(|| save::placeholder(i)))
            .collect();
        let typed = old.iter().enumerate().filter(|&(i, t)| *t != save::placeholder(i) && release.get(i) != Some(t) && file.get(i) != Some(t));
        let mut taken = vec![false; titles.len()];
        let mut homeless = Vec::new();
        for (i, title) in typed {
            let away = |j: usize| (new_starts[j] - starts[i]).abs();
            let nearest = (0..titles.len()).filter(|&j| !taken[j] && away(j) <= SAME_PLACE_S).min_by(|&a, &b| away(a).total_cmp(&away(b)));
            match nearest {
                Some(j) => {
                    titles[j] = title.clone();
                    taken[j] = true;
                }
                None => homeless.push((i, title)),
            }
        }
        for (i, title) in homeless {
            if titles.get(i) == Some(&save::placeholder(i)) && !taken[i] {
                titles[i] = title.clone();
            }
        }
        self.titles = titles;
    }

    // ------------------------------------------------------------------ Discogs

    /// Asks for the release in the Release field, unless one is already on its way.
    fn start_discogs(&mut self) {
        if self.discogs_job.is_some() || self.discogs_ref.trim().is_empty() {
            return;
        }
        let Some(id) = discogs::parse_release_ref(&self.discogs_ref) else {
            // The page Discogs shows first is often that of all versions together.
            if self.discogs_ref.contains("/master/") {
                self.report(About::Release, "That link covers several versions", "Open one version on Discogs and copy its link.");
            } else {
                self.report(About::Release, "That is no Discogs release", "Paste the link of the record's page, or its number.");
            }
            return;
        };
        self.solved(About::Release);
        #[cfg(test)]
        self.release_jobs.push(id);
        let slot: DiscogsSlot = Arc::new(Mutex::new(None));
        let (out, fetch) = (slot.clone(), self.fetch_release);
        // A job that is canceled or replaced writes into a slot nobody reads.
        std::thread::spawn(move || {
            let r = fetch(id);
            *out.lock().unwrap() = Some(r);
        });
        self.discogs_job = Some(slot);
    }

    fn release_not_loaded(&mut self, failure: discogs::Failure) {
        use discogs::Failure;
        let (what, fix) = match failure {
            Failure::NotFound => ("Release not found", "Check the number or address, then load again."),
            Failure::TooMany => ("Discogs asks to wait", "Try again in a minute."),
            Failure::Refused(_) => ("Discogs refused the token", "Enter a new token in Settings."),
            Failure::Unreachable(_) => ("Can't reach Discogs", "Check the network, then load again."),
            Failure::Other(_) => ("Can't load the release", "Try again later."),
        };
        self.report(About::Release, what, fix).cause = failure.to_string();
    }

    /// Forgets the release and stops loading one; titles and album stay.
    fn remove_release(&mut self) {
        self.discogs_job = None;
        self.solved(About::Release);
        if self.discogs.take().is_some() {
            self.history.rewrite(|d| d.release_side = None);
            self.renumber_placeholders();
            self.record("Discogs release removed");
        }
    }

    /// Records what was typed and is not yet a step, so that Undo brings it back after
    /// something else wrote over it.
    fn keep_typed(&mut self) {
        self.record("Titles typed");
    }

    fn file_stem(&self) -> String {
        self.audio
            .as_ref()
            .and_then(|a| a.path.as_ref())
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn set_release(&mut self, release: discogs::Release) {
        self.keep_typed();
        self.solved(About::Release);
        // The steps before belong to no side of another release.
        if self.discogs.as_ref().is_none_or(|d| d.release.json["id"] != release.json["id"]) {
            self.history.rewrite(|d| d.release_side = None);
        }
        let sides = discogs::sides(&release.json);
        let side = Some(discogs::guess_side(&sides, &self.file_stem()));
        let (name, year, labels) = discogs::summary_parts(&release.json);
        let year = year.map(|y| y.to_string()).unwrap_or_default();
        let details = [year, labels].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
        self.discogs = Some(DiscogsState {
            name,
            details,
            album: discogs::album_name(&release.json),
            sides,
            side,
            release,
        });
        self.apply_discogs_titles();
        self.record("Titles from Discogs");
    }

    /// Track titles of the chosen side into the track table, the album into "Artist - Album".
    fn apply_discogs_titles(&mut self) {
        let titles = self.release_titles();
        let Some(d) = self.discogs.as_ref().filter(|d| d.side.is_some()) else { return };
        self.album = d.album.clone();
        for (t, name) in self.titles.iter_mut().zip(&titles) {
            *t = name.clone();
        }
    }

    /// The titles the release has for the chosen side.
    fn release_titles(&self) -> Vec<String> {
        let Some(d) = &self.discogs else { return Vec::new() };
        let Some(side) = &d.side else { return Vec::new() };
        let tags = discogs::build_album_tags(&d.release, &self.tag_opts);
        discogs::side_titles(&tags, &d.sides, side)
    }

    /// Takes the titles of another side of the release.
    fn choose_release_side(&mut self, side: String) {
        self.keep_typed();
        let Some(d) = &mut self.discogs else { return };
        d.side = Some(side);
        self.apply_discogs_titles();
        self.record("Discogs sides changed");
    }

    /// Splits into the track count of the release.
    fn split_into(&mut self, n: usize) {
        self.keep_typed();
        self.settings.track_count = n as u32;
        self.redetect(&format!("Detected again for {n} tracks"));
    }

    /// Tracks of the chosen side, or None while no release is used.
    fn discogs_side_count(&self) -> Option<usize> {
        let d = self.discogs.as_ref()?;
        let side = d.side.as_ref()?;
        Some(discogs::side_tracks(&d.sides, side).map_or_else(|| d.sides.iter().map(|(_, v)| v.len()).sum(), |t| t.len()))
    }

    /// Discogs tags per slice (None for slices beyond the side's tracklist).
    fn slice_tags(&self, added: &str) -> Vec<Option<discogs::Tags>> {
        let used = self.discogs.as_ref().and_then(|d| Some((d, d.side.as_ref()?)));
        match (used, self.discogs_tag) {
            (Some((d, side)), true) => {
                let opts = discogs::AlbumOptions { added: added.to_string(), ..self.tag_opts.clone() };
                let tags = discogs::build_album_tags(&d.release, &opts);
                discogs::slice_tags(&tags, &d.sides, side, &self.titles)
            }
            _ => vec![None; self.titles.len()],
        }
    }

    /// Track regions (start, end) as the RX marker list and the LosslessCut project have them:
    /// every track has a start and an end marker of its own.
    fn slices(&self) -> Vec<(f64, f64)> {
        let cuts: Vec<(f64, f64)> = self.cuts.iter().map(|c| (c.pos, c.gap_start())).collect();
        let r = detect::regions(self.side_start, self.side_end, &cuts, &self.settings);
        // A hand-moved end marker (see `Drag::Handle(Handle::End)`) is stored as an
        // override; the automatic region bounds are only the starting point.
        let mut out = r;
        for (i, e) in self.end_overrides.iter() {
            if let Some(x) = out.get_mut(*i) { x.1 = *e; }
        }
        // A track never runs into the next one.
        for i in 1..out.len() {
            let next = out[i].0;
            let prev = &mut out[i - 1];
            prev.1 = prev.1.min(next).max(prev.0);
        }
        out
    }

    /// Moves the start of track `i`. A track starts at its cut (the numbered flag at the
    /// bottom), so the cut moves along; the first track starts at the side start.
    fn set_start(&mut self, i: usize, t: Option<f64>) {
        let Some(t) = t else { return };
        if i == 0 {
            self.side_start = t;
        } else if i <= self.cuts.len() {
            // A track that fills the pause before this start goes on to fill it.
            let fills = self.fills_pause(i - 1);
            let c = &mut self.cuts[i - 1];
            c.manual |= c.pos != t;
            c.pos = t;
            if fills {
                self.end_overrides.insert(i - 1, t);
            }
            self.saved_end_follows(i - 1);
        }
    }

    /// `t` as far as the start of track `i` can go there: the track before and the track
    /// itself keep `MIN_TRACK_S`. The end of the one before follows (see `slices`).
    fn limit_start(slices: &[(f64, f64)], i: usize, t: f64) -> f64 {
        let min = i.checked_sub(1).and_then(|p| slices.get(p)).map_or(0.0, |r| r.0 + MIN_TRACK_S);
        let max = slices.get(i).map_or(f64::MAX, |r| r.1 - MIN_TRACK_S);
        t.max(min).min(max).max(0.0)
    }

    /// Stores a hand-moved end marker; `None` clears the override.
    fn set_end(&mut self, i: usize, t: Option<f64>) {
        self.end_overrides.retain(|k, _| *k != i);
        if let Some(t) = t {
            self.end_overrides.insert(i, t);
        }
    }

    // ------------------------------------------------------------------ undo / redo

    /// The cut list as it is now: what a history step saves.
    fn doc(&self) -> Doc {
        Doc {
            cuts: self.cuts.clone(),
            end_overrides: self.end_overrides.clone(),
            side_start: self.side_start,
            side_end: self.side_end,
            detected_start: self.detected_start,
            titles: self.titles.clone(),
            album: self.album.clone(),
            edited: self.edited,
            from_saved: self.from_saved,
            own_gapless: self.own_gapless,
            settings: self.settings.clone(),
            applied: self.applied.clone(),
            threshold_db: self.threshold_db,
            faults: self.faults.clone(),
            release_side: self.discogs.as_ref().and_then(|d| d.side.clone()),
        }
    }

    fn restore(&mut self, d: &Doc) {
        self.cuts = d.cuts.clone();
        self.end_overrides = d.end_overrides.clone();
        self.side_start = d.side_start;
        self.side_end = d.side_end;
        self.detected_start = d.detected_start;
        self.titles = d.titles.clone();
        self.album = d.album.clone();
        self.edited = d.edited;
        self.from_saved = d.from_saved;
        self.own_gapless = d.own_gapless;
        self.settings = d.settings.clone();
        self.applied = d.applied.clone();
        self.threshold_db = d.threshold_db;
        self.faults = d.faults.clone();
        if let Some(release) = &mut self.discogs {
            release.side = d.release_side.clone();
        }
        self.selected = self.selected.filter(|i| *i <= self.cuts.len());
        self.selected_fault = self.selected_fault.filter(|i| *i < self.faults.len());
    }

    /// Records the cut list as a new step (nothing happens when it did not change).
    fn record(&mut self, label: impl Into<String>) {
        let doc = self.doc();
        self.history.commit(doc, label);
    }

    /// Records a step after a flag was dragged. Dragging a flag and putting it
    /// back where it was is no step; only "edited" would differ then, so that flag
    /// goes back to the value before the drag.
    fn record_drag(&mut self, label: impl Into<String>) {
        if let Some(cur) = self.history.current() {
            // A start that is back where it was was not set by hand in this drag.
            if self.cuts.len() == cur.cuts.len() {
                for (c, was) in self.cuts.iter_mut().zip(&cur.cuts) {
                    if c.pos == was.pos {
                        c.manual = was.manual;
                    }
                }
            }
            if (Doc { edited: cur.edited, ..self.doc() }) == *cur {
                self.edited = cur.edited;
            }
        }
        self.record(label);
    }

    fn undo(&mut self) {
        let step = self.history.undo().map(|(d, l)| (d.clone(), l.to_owned()));
        if let Some((d, label)) = step {
            self.restore(&d);
            self.toast(format!("Undone: {label}"));
        }
    }

    fn redo(&mut self) {
        let step = self.history.redo().map(|(d, l)| (d.clone(), l.to_owned()));
        if let Some((d, label)) = step {
            self.restore(&d);
            self.toast(format!("Redone: {label}"));
        }
    }

    fn add_cut(&mut self, t: f64) {
        if t <= self.side_start + 0.2 || t >= self.side_end - 0.2 {
            return;
        }
        if self.cuts.iter().any(|c| (c.pos - t).abs() < 0.2) {
            return;
        }
        let before = self.doc();
        let idx = self.cuts.iter().position(|c| c.pos > t).unwrap_or(self.cuts.len());
        self.cuts.insert(idx, Cut { pos: t, pause: None, confidence: 1.0, manual: true });
        self.titles.insert(idx + 1, format!("Track {:02}", idx + 2));
        // Track indices after the split move up by one. The split track keeps its start
        // and gets the new cut as its end. An end set by hand goes to the later track,
        // unless it is before the cut.
        self.shift_overrides(idx + 1, true);
        if let Some(end) = self.end_overrides.get(&idx).copied().filter(|e| *e > t + MIN_TRACK_S) {
            self.set_end(idx, None);
            self.set_end(idx + 1, Some(end));
        }
        // In a pause, the new track goes on to the next start.
        self.restore_pause_end(idx + 1);
        let slices = self.slices();
        if slices[idx..=idx + 1].iter().any(|r| r.1 - r.0 < MIN_TRACK_S - EXACT_S) {
            self.restore(&before);
            return;
        }
        self.renumber_placeholders();
        self.edited = true;
        self.selected = Some(idx + 1);
        self.scroll_table_to = self.selected;
        self.record(format!("Split at {}", fmt_time(t)));
    }

    /// Track indices >= `from` move up (insert) or down (remove) among the hand-set ends.
    fn shift_overrides(&mut self, from: usize, up: bool) {
        let m = &mut self.end_overrides;
        if up {
            let keys: Vec<usize> = m.keys().copied().filter(|k| *k >= from).collect();
            for k in keys.into_iter().rev() {
                let v = m.remove(&k).unwrap();
                m.insert(k + 1, v);
            }
        } else {
            // The entry of the track that goes, before the next one takes its index.
            m.remove(&from);
            let keys: Vec<usize> = m.keys().copied().filter(|k| *k > from).collect();
            for k in keys {
                let v = m.remove(&k).unwrap();
                m.insert(k - 1, v);
            }
        }
    }

    fn remove_cut(&mut self, i: usize) {
        if i < self.cuts.len() {
            // A later track in the pause has no end of its own, unless one was set by hand.
            let no_end = self.starts_in_pause(i + 1) && (self.fills_pause(i + 1) || !self.end_overrides.contains_key(&(i + 1)));
            self.cuts.remove(i);
            self.titles.remove(i + 1);
            // The two tracks become one with the earlier start and the later end. This is
            // the end set by hand, or else the automatic one. If the later track only
            // filled the pause, the earlier track keeps its end.
            let later = self.end_overrides.remove(&(i + 1));
            if !no_end || self.starts_in_pause(i) {
                self.set_end(i, later);
            }
            self.shift_overrides(i + 1, false);
            self.restore_pause_end(i);
            self.renumber_placeholders();
            self.edited = true;
            // The joined track stays selected.
            self.selected = Some(i);
            self.scroll_table_to = self.selected;
            self.record(format!("Tracks {:02} and {:02} joined", i + 1, i + 2));
        }
    }

    fn renumber_placeholders(&mut self) {
        for (i, names) in self.titles.iter_mut().enumerate() {
            if names.starts_with("Track ") && names[6..].chars().all(|c| c.is_ascii_digit()) {
                *names = format!("Track {:02}", i + 1);
            }
        }
    }

    /// Reads the track names beside the side into the title column.
    fn load_names_from_side(&mut self) {
        let Some(p) = self.audio.as_ref().and_then(|a| a.path.as_deref()).map(export::sidecars).map(|s| s.names) else { return };
        self.keep_typed();
        self.look_for_names_file();
        match std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display())).and_then(|t| {
            let names = export::parse_track_names(&t);
            if names.is_empty() { Err(format!("{} contains no track names", p.display())) } else { Ok((names, t)) }
        }) {
            Ok((names, text)) => {
                self.remember_names_file(&p, &text);
                let n = names.len().min(self.titles.len());
                self.take_names(&names);
                self.solved(About::Names);
                self.toast(format!("{n} track names read"));
                self.record("Track names from file");
            }
            Err(e) => {
                let file = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let fix = format!("Put one name per line in {file}, then try again.");
                self.report(About::Names, "No track names read", fix).cause = e;
            }
        }
    }

    // ------------------------------------------------------------------ export

    fn titled_slices(&self) -> Vec<Slice> {
        self.slices()
            .iter()
            .zip(&self.titles)
            .map(|(r, t)| Slice { start: r.0, end: r.1, title: t.clone() })
            .collect()
    }

    /// Exports the tracks; files that exist are asked about, unless they are in `replace`.
    /// Everything it needs is taken along: the side may change while it runs.
    fn start_export(&mut self, ctx: &egui::Context, replace: &[String]) {
        if self.export_job.is_some() {
            return;
        }
        let Some(a) = self.audio.clone() else { return };
        let format = self.format;
        if format == Format::Copy && (self.ffmpeg.is_none() || a.path.is_none()) {
            return;
        }
        let base = match &self.out_dir {
            Some(d) => d.clone(),
            None => {
                let Some(d) = (self.system.pick_folder)() else { return };
                self.out_dir = Some(d.clone());
                self.out_dir_chosen = true;
                d
            }
        };
        // The folder named after the side is made when it is missing; a chosen one is not
        // made again after it has gone.
        let parent = base.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        if base.exists() && !base.is_dir() {
            return self.export_refused(NO_FOLDER.0, NO_FOLDER.1);
        }
        if !base.exists() && (self.out_dir_chosen || !parent.is_dir()) {
            return self.export_refused("The folder is gone", NO_FOLDER.1);
        }
        let slices = self.titled_slices();
        let tags = self.slice_tags(&discogs::now_added());
        if self.discogs.is_some() && self.discogs_tag {
            discogs::save_options(&self.tag_opts);
        }
        let folder = match (self.album_folder, tags.iter().flatten().next()) {
            (true, Some(t)) => base.join(discogs::album_dir(t)),
            _ => base,
        };
        let ext = format.ext(a.path.as_deref());
        let names: Vec<String> = slices.iter().enumerate().map(|(i, s)| export::named_slice(i, s, tags[i].as_ref(), &ext)).collect();
        // The side itself stays as it is.
        if a.path.as_deref().is_some_and(|side| names.iter().any(|n| export::same_file(side, &folder.join(n)))) {
            return self.export_refused("A track would replace the recording", NO_FOLDER.1);
        }
        let existing: Vec<String> = names.iter().filter(|n| folder.join(n).exists()).cloned().collect();
        if existing.iter().any(|f| !replace.contains(f)) {
            self.dialog = Some(Dialog::Replace { files: existing, then: Then::Export });
            return;
        }

        let side = a.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Demo".into());
        let job = Arc::new(Mutex::new(ExportStatus { total: slices.len(), ext, side, side_no: self.side_no, ..Default::default() }));
        let status = job.clone();
        let cancel = job.lock().unwrap().cancel.clone();
        let fade = if self.fades { 0.01 } else { 0.0 };
        // Marked faults are left out of FLAC / WAV ("Original" cannot cut them out).
        let removals = if self.export_without_faults && format != Format::Copy { faults::removals(&self.faults, a.rate, a.frames()) } else { Vec::new() };
        let ffmpeg = self.ffmpeg.clone();
        let ctx = ctx.clone();
        #[cfg(test)]
        let after_track = self.after_track.clone();
        std::thread::spawn(move || {
            let end = ExportEnd { status, ctx };
            // Before any track is written.
            if let Err(e) = std::fs::create_dir_all(&folder).and_then(|()| export::probe_folder(&folder)) {
                let mut s = end.status.lock().unwrap();
                s.what = Some(NO_FOLDER);
                s.error = Some(format!("{}: {e}", folder.display()));
                return;
            }
            export::remove_stale_temps(&folder, std::time::SystemTime::now());
            let total = slices.len();
            for (i, s) in slices.iter().enumerate() {
                let path = folder.join(&names[i]);
                let written = export::write_track(&a, s, i + 1, total, format, fade, tags[i].as_ref(), &path, &removals, ffmpeg.as_deref(), &cancel);
                match written {
                    Ok(()) => end.status.lock().unwrap().done = i + 1,
                    Err(export::Stop::Canceled) => {
                        end.status.lock().unwrap().canceled = true;
                        return;
                    }
                    Err(export::Stop::Failed(e)) => {
                        end.status.lock().unwrap().error = Some(format!("{}: {e}", names[i]));
                        return;
                    }
                }
                #[cfg(test)]
                if let Some(hook) = &after_track {
                    hook(i);
                }
            }
        });
        self.export_job = Some(job);
        self.dialog = None;
    }

    // ------------------------------------------------------------------ view helpers

    fn duration(&self) -> f64 {
        self.audio.as_ref().map(|a| a.duration()).unwrap_or(1.0)
    }

    fn clamp_view(&mut self) {
        let dur = self.duration();
        self.view_len = self.view_len.clamp(0.05, dur.max(0.05));
        self.view_start = self.view_start.clamp(0.0, (dur - self.view_len).max(0.0));
    }

    fn zoom_at(&mut self, t: f64, factor: f64) {
        let rel = (t - self.view_start) / self.view_len;
        self.view_len *= factor;
        self.clamp_view();
        self.view_start = t - rel * self.view_len;
        self.clamp_view();
    }

    fn show_range(&mut self, a: f64, b: f64) {
        self.view_len = (b - a).max(0.05);
        self.view_start = a;
        self.clamp_view();
    }

    /// How sure the pause before track `i` is, if it is unclear enough to check. A start
    /// set by hand is no guess, and neither is the first one.
    fn unsure_start(&self, i: usize) -> Option<f32> {
        let cut = self.cuts.get(i.checked_sub(1)?)?;
        (!cut.manual && cut.confidence < 0.6).then_some(cut.confidence)
    }

    /// The pauses found and asked for, when there are fewer tracks than the count the
    /// side was split for.
    fn missing_pauses(&self) -> Option<(usize, usize)> {
        let want = self.applied.track_count as usize;
        (self.cuts.len() + 1 < want).then(|| (self.cuts.len(), want - 1))
    }

    /// Track counts by how sure their start is (sure, to check, by hand); they add
    /// up to the track count.
    fn track_counts(&self) -> (usize, usize, usize) {
        let unsure = (0..=self.cuts.len()).filter(|i| self.unsure_start(*i).is_some()).count();
        let manual = self.cuts.iter().filter(|c| c.manual).count();
        (self.cuts.len() + 1 - unsure - manual, unsure, manual)
    }

    /// Selects a track everywhere (waveform and table) and scrolls the table to its
    /// row. From the table the waveform follows if the track start is out of view.
    fn select_track(&mut self, i: Option<usize>, from_table: bool) {
        let n = self.cuts.len() + 1;
        self.selected = i.filter(|i| *i < n);
        let Some(i) = self.selected else { return };
        // Its row is shown whole, wherever the selection came from.
        self.scroll_table_to = Some(i);
        if from_table {
            if let Some((s, _)) = self.slices().get(i).copied() {
                if s < self.view_start || s > self.view_start + self.view_len {
                    self.view_start = s - self.view_len * 0.25;
                    self.clamp_view();
                }
            }
        }
    }

    /// The track that contains time `t` (none in pauses or outside the music).
    fn track_at(&self, t: f64) -> Option<usize> {
        self.slices().iter().position(|(s, e)| t >= *s && t <= *e)
    }

    /// A time could be read: the problem about one that could not is over.
    fn solved_time(&mut self) {
        self.solved(About::Time);
    }

    /// A typed text that is no time: a problem until a time can be read.
    fn bad_time(&mut self, text: &str) {
        const SHOWN: usize = 20;
        let mut shown: String = text.chars().take(SHOWN).collect();
        if shown.len() < text.len() {
            shown.push('…');
        }
        self.report(About::Time, format!("\"{shown}\" is not a time"), TIME_FIX);
    }

    /// Applies a start time typed into the table.
    fn type_start(&mut self, i: usize, text: &str) {
        let Some(t) = parse_time_input(text) else {
            self.bad_time(text);
            return;
        };
        self.solved_time();
        let slices = self.slices();
        if let Some(&was) = slices.get(i) {
            let t = Self::limit_start(&slices, i, t);
            let before = self.doc();
            self.set_start(i, Some(t));
            if self.slices()[i] == was {
                self.restore(&before);
                return;
            }
            self.edited = true;
            self.record(format!("Start of track {:02} set to {}", i + 1, fmt_time(t)));
        }
    }

    /// Applies an end time typed into the table.
    fn type_end(&mut self, i: usize, text: &str) {
        let Some(t) = parse_time_input(text) else {
            self.bad_time(text);
            return;
        };
        self.solved_time();
        let slices = self.slices();
        if let Some(&was) = slices.get(i) {
            let next_start = slices.get(i + 1).map(|x| x.0).unwrap_or(self.duration());
            let t = t.min(next_start).max(was.0 + MIN_TRACK_S);
            let before = self.doc();
            self.set_end(i, Some(t));
            if self.slices()[i] == was {
                self.restore(&before);
                return;
            }
            self.edited = true;
            self.record(format!("End of track {:02} set to {}", i + 1, fmt_time(t)));
        }
    }

    /// Joins track `i` with the one before it (removes its start).
    fn join_with_previous(&mut self, i: usize) {
        if i > 0 {
            self.remove_cut(i - 1);
        }
    }

    fn handle_input(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        // The first of several. An open question is answered first.
        if let Some(p) = dropped.into_iter().next() {
            if matches!(self.dialog, Some(Dialog::Unsaved(_) | Dialog::Replace { .. } | Dialog::CancelExport)) {
                self.toast("Answer the question first");
            } else {
                self.leave(ctx, Leave::Open(p));
            }
        }
        self.keys(ctx);
    }

    /// The shortcuts (docs/DESIGN.md, "Keyboard and accessibility"), taken before anything
    /// is drawn, so that no focused control sees a key that is one of them.
    fn keys(&mut self, ctx: &egui::Context) {
        use egui::{Event, Key, Modifiers};
        let typing = ctx.text_edit_focused();
        let reading = self.dialog == Some(Dialog::Licenses);
        let (mut space, mut esc, mut del, mut m, mut home) = (false, false, false, false, false);
        let (mut cleared, mut entered, mut tabbed) = (false, false, false);
        ctx.input_mut(|i| {
            i.events.retain(|e| {
                let Event::Key { key, pressed: true, repeat, modifiers, .. } = *e else { return true };
                // An extra Alt, Ctrl or Shift makes it another key.
                let plain = modifiers.matches_exact(Modifiers::NONE);
                // Held down, these act once. What a field needs stays with it; Space and,
                // outside a field, the others never reach a control: Enter presses it.
                let taken = match key {
                    Key::Escape => {
                        cleared = true;
                        esc |= plain && !repeat;
                        return !repeat;
                    }
                    Key::Enter => {
                        entered |= typing;
                        return !repeat;
                    }
                    Key::Tab => {
                        tabbed = true;
                        return true;
                    }
                    _ if typing => return true,
                    // The start of the text, not of the music.
                    Key::Home if reading => return true,
                    Key::Space => &mut space,
                    Key::Delete => &mut del,
                    Key::M => &mut m,
                    Key::Home => &mut home,
                    _ => return true,
                };
                *taken |= plain && !repeat;
                false
            })
        });
        // egui has already taken the focus away on Esc: whether a field was typed in is
        // what the frame before says.
        self.focus.ended_typing = esc && self.focus.typing;
        // Outside a field Esc leaves the focus where it is (a menu or dialog that closes
        // sends it back itself).
        if cleared && !self.focus.typing && self.dialog.is_none() && !egui::Popup::is_any_open(ctx) {
            if let Some(id) = self.focus.last {
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
        // Enter ends a field and takes the focus away; the next Tab moves it on from
        // that field, as egui does from a focused one.
        if entered {
            self.focus.place = ctx.memory(|m| m.focused());
        } else if tabbed && ctx.memory(|m| m.focused().is_none()) {
            if let Some(id) = self.focus.place.take().filter(|id| ctx.read_response(*id).is_some()) {
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
        if self.audio.is_none() {
            return;
        }
        // A running drag is over with any Esc, as egui ends its own: Shift may well be
        // held from marking a fault.
        if esc || (cleared && self.drag.is_some()) {
            self.escape(ctx);
        }
        if space {
            self.player.toggle();
        }
        // A menu or a dialog takes only Space and Esc; a drop-down takes its own keys.
        if typing || self.dialog.is_some() || egui::Popup::is_any_open(ctx) || crate::ui::widgets::drop_down_focused(ctx) {
            return;
        }
        // Up and Down belong to whatever control has the focus, the waveform apart: it
        // also has Left and Right to itself.
        let focused = ctx.memory(|m| m.focused());
        let on_wave = focused == Some(wave::wave_id());
        let free = focused.is_none() || on_wave;
        let (undo, redo, up, down, seek) = ctx.input_mut(|i| {
            let mut seek = 0.0;
            if on_wave {
                for (modifiers, step) in [(Modifiers::SHIFT, SEEK_FINE_S), (Modifiers::NONE, SEEK_S)] {
                    let right = take_exact(i, modifiers, Key::ArrowRight) as f64;
                    let left = take_exact(i, modifiers, Key::ArrowLeft) as f64;
                    seek += (right - left) * step;
                }
            }
            // Ctrl+Z goes back, Ctrl+Y or Ctrl+Shift+Z forward (Cmd on a Mac). Held down,
            // they go on.
            let redo = (take_exact(i, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) + take_exact(i, Modifiers::COMMAND, Key::Y)) > 0;
            let undo = take_exact(i, Modifiers::COMMAND, Key::Z) > 0;
            let up = free && take_exact(i, Modifiers::NONE, Key::ArrowUp) > 0;
            let down = free && take_exact(i, Modifiers::NONE, Key::ArrowDown) > 0;
            (undo, redo, up, down, seek)
        });
        if seek != 0.0 {
            self.seek_by(seek);
        }
        // Nothing edits a side while another one is opening, or under a drag: it could
        // then hold another cut.
        let open = !self.results_wait();
        let (undo, redo, del, m) = (undo && open, redo && open, del && open, m && open);
        if undo {
            self.undo();
        }
        if redo {
            self.redo();
        }
        if del {
            // A selected fault comes first (like Esc): Delete removes its mark.
            if let Some(i) = self.selected_fault.filter(|i| *i < self.faults.len()) {
                self.delete_fault(i);
            } else if let Some(i) = self.selected {
                self.join_with_previous(i);
            }
        }
        if m {
            self.add_cut(self.player.position());
        }
        if home {
            self.player.seek(self.side_start);
        }
        let n = self.cuts.len() + 1;
        if up {
            let i = self.selected.map(|i| i.saturating_sub(1)).unwrap_or(0);
            self.select_track(Some(i), true);
        }
        if down {
            let i = self.selected.map(|i| (i + 1).min(n - 1)).unwrap_or(0);
            self.select_track(Some(i), true);
        }
    }

    /// Esc closes one thing: a running drag, else the topmost of menu, dialog, fault
    /// selection and panel. A field being typed in, a slider drag, a menu and a dialog
    /// end themselves.
    fn escape(&mut self, ctx: &egui::Context) {
        if let Some(drag) = self.drag.take() {
            // What was dragged goes back to where it was before the drag.
            if let Drag::Pan { view_start, .. } = drag {
                self.view_start = view_start;
                self.clamp_view();
            } else if let Some(d) = self.history.current().cloned() {
                self.restore(&d);
            }
        } else if self.focus.typing || self.dialog.is_some() || ctx.input(|i| i.pointer.any_down()) || egui::Popup::is_any_open(ctx) {
        } else if self.selected_fault.is_some() {
            self.selected_fault = None;
        } else {
            self.tool = None;
        }
    }

    /// Looks after the keyboard focus once everything is drawn: it goes back to where it
    /// was when a dialog or a menu closes.
    fn keep_focus(&mut self, ctx: &egui::Context) {
        let focused = ctx.memory(|m| m.focused());
        self.focus.typing = ctx.text_edit_focused();
        crate::ui::widgets::remember_focus(ctx);
        self.focus.last = focused;
        if focused.is_some() || ctx.input(|i| i.pointer.any_pressed()) {
            self.focus.place = None;
        }
        if self.dialog.is_some() || egui::Popup::is_any_open(ctx) {
            self.focus.covered = true;
            self.focus.restore = false;
        } else if std::mem::take(&mut self.focus.covered) {
            // In the next frame the closed layer still shuts out what lies below.
            self.focus.restore = true;
            ctx.request_repaint();
        } else if std::mem::take(&mut self.focus.restore) {
            if let Some(id) = self.focus.return_to.filter(|_| focused.is_none()) {
                ctx.memory_mut(|m| m.request_focus(id));
                ctx.request_repaint();
            }
        } else {
            self.focus.return_to = focused;
        }
    }

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.shot else { return };
        shot.frame += 1;
        ctx.request_repaint();
        if shot.frame >= 120 && !shot.requested {
            shot.requested = true;
            let slot = shot.slot.clone();
            ctx.request_screenshot(move |img| *slot.lock().unwrap() = Some(img));
        }
        let img = shot.slot.lock().unwrap().take();
        if let Some(img) = img {
            if let Err(e) = save_png(&shot.path, &img) {
                eprintln!("screenshot: {e}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for SlicerApp {
    /// A check picture must not show what the pointer happens to be over.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        use egui::Event;
        if self.shot.is_some() {
            input.events.retain(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. } | Event::MouseWheel { .. }));
        }
    }

    /// Also called while the window is minimized, when `ui` is not.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.guard_close(ctx);
        // A close that waits for the export goes on also while nothing is drawn.
        self.poll_export(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl SlicerApp {
    /// One frame of the whole window; tests draw through this without eframe.
    fn draw(&mut self, ui: &mut egui::Ui) {
        use crate::ui::theme::{self, metric, space};
        let ctx = ui.ctx().clone();
        if self.emulate_focus {
            ctx.input_mut(|i| i.focused = true);
        }
        let tool = self.tool;
        self.guard_close(&ctx);
        // Without the button nothing is dragged. The waveform does not see the end of a drag
        // while another side is loading: it is not drawn then.
        if self.dragging() && !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.end_drag();
        }
        // Before what is due is taken: a side that arrives waits for it.
        self.poll_jobs();
        self.poll_export(&ctx);
        // The focused field is left before it is drawn, so that it applies what was typed.
        let due = self.pending.take();
        if due.is_some() {
            ctx.memory_mut(|m| {
                if let Some(field) = m.focused() {
                    m.surrender_focus(field);
                }
            });
        }
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true)))) {
            self.look_for_names_file();
        }
        self.poll_updates(&ctx);
        self.poll_faults();
        self.sync_detection();
        self.handle_input(&ctx);
        // The meter reads while playing, once more after a stop (for what was sent since)
        // and then falls until it rests.
        let playing = self.player.is_playing();
        let unread = playing || self.meter.live;
        if unread || self.meter.moving() {
            let peaks = if unread { self.player.take_peaks() } else { [0.0; 2] };
            self.meter.read(peaks, ctx.input(|i| i.stable_dt).min(0.1));
        }
        self.meter.live = playing;
        // Nothing is saved from a side that is about to be replaced.
        if self.loading.is_some() && matches!(self.dialog, Some(Dialog::Export | Dialog::Replace { then: Then::Export, .. })) {
            self.dialog = None;
        }

        self.top_bar(ui);
        self.problem_bar(ui);
        self.cut_bar(ui);
        // Tab goes in the order things are drawn: table, panel, strip, footer. So their
        // places are fixed first. The waveform takes no focus and comes last: a field has
        // then applied what was typed before a click there moves the rows.
        let mut rest = ui.available_rect_before_wrap();
        let foot = cut_bottom(&mut rest, metric::FOOT_H);
        let strip = cut_right(&mut rest, metric::STRIP_W);
        let open_panel = self.tool.is_some() && self.audio.is_some();
        let panel = cut_right(&mut rest, if open_panel { metric::PANEL_W } else { 0.0 });
        // egui sets a side panel a point to the right of its place: the waveform and the
        // table reach up to it, over its separator line.
        if open_panel {
            rest.max.x += 1.0;
        }
        let region = |ui: &mut egui::Ui, name: &str, rect| {
            ui.new_child(egui::UiBuilder::new().scope_id(egui::Id::unique(("region", name))).max_rect(rect))
        };
        // The tool clicked in the frame before: its panel was drawn once more since, so
        // that a field being typed in there is left, not lost.
        let clicked = self.tool_clicked.take();
        let mut lane = rest;
        egui::CentralPanel::default().frame(theme::canvas()).show(&mut region(ui, "central", rest), |ui| {
            if self.audio.is_some() && self.loading.is_none() {
                self.wave_stop(ui);
            }
            if self.audio.is_some() {
                let window = ctx.content_rect().height();
                let (height, top) = if window < metric::TINY_WINDOW {
                    (metric::TABLE_H_TINY, 2)
                } else if window < metric::LOW_WINDOW {
                    (metric::TABLE_H_LOW, space::S as i8)
                } else {
                    (metric::TABLE_H, space::S as i8)
                };
                // The table keeps its own room on the right, for its scrollbar.
                let margin = egui::Margin { left: table::MARGIN_LEFT as i8, right: 0, top, bottom: 0 };
                egui::Panel::bottom("tracks")
                    .resizable(false)
                    .exact_size(height)
                    .frame(theme::chrome(margin))
                    .show(ui, |ui| {
                        if self.loading.is_some() {
                            ui.disable();
                        }
                        self.track_table(ui)
                    });
            }
            // What is left is the waveform (or the empty start); the toast floats over it.
            lane = ui.available_rect_before_wrap();
            if self.audio.is_none() || self.loading.is_some() {
                self.start_screen(ui);
            }
        });
        self.panel(&mut region(ui, "panel", panel));
        if let Some(clicked) = clicked {
            self.toggle_tool(clicked);
            ctx.request_repaint();
        }
        self.strip(&mut region(ui, "strip", strip));
        self.footer(&mut region(ui, "footer", foot));
        if self.audio.is_some() && self.loading.is_none() {
            self.wave_area(&mut region(ui, "wave", lane));
        }
        self.show_toast(&ctx, lane);
        self.dialog_window(&ctx);
        match due {
            Some(Pending::Save(then)) => self.save(&ctx, then),
            Some(Pending::Leave(to)) => self.leave(&ctx, to),
            Some(Pending::Bar(asked)) => self.bar_action(&ctx, asked),
            None => {}
        }
        self.drop_overlay(&ctx);

        if self.player.is_playing() || self.meter.live || self.meter.moving() || self.loading.is_some() || self.export_job.is_some() || self.discogs_job.is_some() || self.updates.job.is_some() || self.fault_job.is_some() {
            ctx.request_repaint();
        }
        if self.tool != tool {
            self.keep_typed_album();
        }
        self.keep_focus(&ctx);
        self.screenshot_step(&ctx);
    }
}

/// Takes the presses of `key` with exactly these modifiers, and says how many: egui's
/// `consume_key` also takes one with an extra Alt or Shift.
fn take_exact(i: &mut egui::InputState, modifiers: egui::Modifiers, key: egui::Key) -> usize {
    let mut taken = 0;
    i.events.retain(|e| {
        let hit = matches!(e, egui::Event::Key { key: k, pressed: true, modifiers: m, .. } if *k == key && m.matches_exact(modifiers));
        taken += usize::from(hit);
        !hit
    });
    taken
}

/// Takes `height` off the lower edge of `from`.
fn cut_bottom(from: &mut egui::Rect, height: f32) -> egui::Rect {
    let mut cut = *from;
    cut.min.y = from.max.y - height;
    from.max.y = cut.min.y;
    cut
}

/// Takes `width` off the right edge of `from`.
fn cut_right(from: &mut egui::Rect, width: f32) -> egui::Rect {
    let mut cut = *from;
    cut.min.x = from.max.x - width;
    from.max.x = cut.min.x;
    cut
}

fn save_png(path: &Path, img: &egui::ColorImage) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img.resolution()[0] as u32, img.resolution()[1] as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
    w.write_image_data(&bytes).map_err(|e| e.to_string())
}


/// Reads a time typed by hand: "m:ss", "h:mm:ss", "ss" or "ss.s". Rust reads "nan" and
/// "inf" as numbers too: they are none here, nor is anything below zero.
fn parse_time_input(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    let number = |p: &&str| p.trim().parse::<f64>().ok().filter(|v| *v >= 0.0);
    let nums: Vec<f64> = parts.iter().map(number).collect::<Option<Vec<f64>>>()?;
    let t = match nums.len() {
        1 => nums[0],
        2 => nums[0] * 60.0 + nums[1],
        3 => nums[0] * 3600.0 + nums[1] * 60.0 + nums[2],
        _ => return None,
    };
    t.is_finite().then_some(t)
}

pub fn fmt_time(t: f64) -> String {
    let t = t.max(0.0);
    let cs = (t * 100.0).round() as u64;
    let (m, s, c) = (cs / 6000, (cs / 100) % 60, cs % 100);
    if m >= 60 {
        format!("{}:{:02}:{:02}.{:02}", m / 60, m % 60, s, c)
    } else {
        format!("{m}:{s:02}.{c:02}")
    }
}

/// A time with milliseconds, for fault brackets: "1:12.040".
pub fn fmt_ms(t: f64) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as u64;
    let (m, s, f) = (ms / 60_000, (ms / 1000) % 60, ms % 1000);
    if m >= 60 { format!("{}:{:02}:{:02}.{:03}", m / 60, m % 60, s, f) } else { format!("{m}:{s:02}.{f:03}") }
}

fn fmt_time_short(t: f64, step: f64) -> String {
    if step < 1.0 {
        fmt_time(t)
    } else {
        let s = t.round() as u64;
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// What was found on a side just opened, in one toast: a part that does not fit is left
/// out (the table and the fault list show it too).
fn found_text(tracks: usize, unsure: usize, names: usize, faults: usize) -> String {
    let s = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    let mut text = s(tracks, "track");
    text.push_str(&if unsure > 0 { format!(", {unsure} to check") } else { " found".into() });
    with_counts(text, names, faults)
}

/// `text` with the names and faults that were read, as far as a toast holds them.
fn with_counts(mut text: String, names: usize, faults: usize) -> String {
    for (n, what) in [(names, "name"), (faults, "fault")] {
        let gap = if text.is_empty() { "" } else { " · " };
        let part = format!("{gap}{n} {what}{}", if n == 1 { "" } else { "s" });
        if n > 0 && text.chars().count() + part.chars().count() <= frame::TOAST_CHARS {
            text.push_str(&part);
        }
    }
    text
}

/// "Side A: export canceled", with a long name cut to what a toast holds.
fn of_side(side: &str, text: &str) -> String {
    let room = frame::TOAST_CHARS.saturating_sub(text.chars().count() + 2);
    let side = if side.chars().count() > room {
        side.chars().take(room.saturating_sub(1)).chain(['…']).collect()
    } else {
        side.to_string()
    };
    format!("{side}: {text}")
}

/// Lossy formats by file extension.
fn is_lossy(path: Option<&Path>) -> bool {
    path.and_then(|p| p.extension())
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "mp3" | "m4a" | "aac" | "mp4" | "ogg" | "oga" | "opus" | "wma" | "mka" | "webm"))
}

#[cfg(test)]
mod tests {
    use super::SlicerApp;
    use super::ui_tests::demo_app;

    #[test]
    fn the_first_start_is_blended() {
        let app = SlicerApp::fresh(None);
        assert_eq!(app.spectro_mix, 0.5);
        assert_eq!(app.tool, Some(super::frame::Tool::Split));
        assert!(app.show_level(), "the level curve belongs to the first view");
    }

    #[test]
    fn the_level_curve_belongs_to_split() {
        use super::frame::Tool;
        let mut app = SlicerApp::fresh(None);
        app.tool = Some(Tool::Split);
        assert!(app.show_level());
        app.tool = Some(Tool::Repair);
        assert!(!app.show_level());
        app.tool = None;
        assert!(!app.show_level());
        app.tool = Some(Tool::Split);
        app.level_on = false;
        assert!(!app.show_level());
    }

    #[test]
    fn the_screenshot_mix_takes_a_number_from_0_to_1() {
        for (text, mix) in [("0", 0.0), (" 0.5 ", 0.5), ("1", 1.0)] {
            assert_eq!(super::shot_mix(Some(text)), Some(mix), "{text}");
        }
        for text in ["", "half", "-0.1", "1.1", "NaN", "inf"] {
            assert_eq!(super::shot_mix(Some(text)), None, "{text}");
        }
        assert_eq!(super::shot_mix(None), None);
    }

    #[test]
    fn the_damaged_demo_shows_one_skip_and_one_thump() {
        let found = super::demo_side(true).1;
        let repeats: Vec<_> = found.iter().filter(|f| f.lag().is_some()).collect();
        let thumps: Vec<_> = found.iter().filter(|f| matches!(f.kind, crate::faults::Kind::Thump { .. })).collect();
        assert_eq!(repeats.len(), 1, "{found:?}");
        assert!((repeats[0].len() - 3.6).abs() < 0.01, "{found:?}");
        assert_eq!(thumps.len(), 1, "{found:?}");
        assert!(thumps[0].start > 92.3 && thumps[0].start < 92.4, "{found:?}");
    }

    #[test]
    fn faults_stay_between_their_neighbours_and_belong_to_the_edit_history() {
        let mut app = demo_app();
        let cuts_before = app.slices();
        app.add_fault(50.0, 51.0);
        // A second mark overlapping the first is trimmed to where the first ends.
        app.add_fault(50.5, 52.0);
        assert_eq!(app.faults.len(), 2);
        assert!((app.faults[1].start - 51.0).abs() < 1e-9);
        // A bracket never crosses the next fault, nor its own other bracket.
        app.set_fault_edge(0, true, 60.0);
        assert!((app.faults[0].end - 51.0).abs() < 1e-9);
        app.set_fault_edge(1, false, 53.0);
        assert!(app.faults[1].start < app.faults[1].end);
        app.delete_fault(0);
        assert_eq!(app.faults.len(), 1);
        app.undo();
        assert_eq!(app.faults.len(), 2, "Undo brings the deleted mark back");
        // Faults never change the tracks.
        assert_eq!(app.slices(), cuts_before);
    }

    /// A time inside the second track, far from its boundaries.
    fn inside_second_track(app: &SlicerApp) -> f64 {
        let (s, e) = app.slices()[1];
        (s + e) / 2.0
    }

    #[test]
    fn a_moved_start_flag_comes_back_with_undo_and_forward_with_redo() {
        let mut app = demo_app();
        let before = app.slices()[2].0;
        assert!(!app.history.can_undo(), "a freshly detected side has nothing to undo");
        // What a drag of the start flag does: move, then record when the drag ends.
        app.set_start(2, Some(before + 1.0));
        app.edited = true;
        app.record_drag("Start flag of track 03 moved");
        assert_eq!(app.slices()[2].0, before + 1.0);
        assert!(app.history.can_undo() && !app.history.can_redo());

        app.undo();
        assert_eq!(app.slices()[2].0, before, "the flag is where it was");
        assert!(!app.edited, "nothing is edited any more");
        assert_eq!(app.toast.as_ref().unwrap().text, "Undone: Start flag of track 03 moved");
        assert!(!app.history.can_undo() && app.history.can_redo());

        app.redo();
        assert_eq!(app.slices()[2].0, before + 1.0);
        assert_eq!(app.toast.as_ref().unwrap().text, "Redone: Start flag of track 03 moved");
        app.undo();
        app.undo();
        assert!(!app.history.can_undo(), "nothing before the detected state");
    }

    #[test]
    fn a_split_and_a_join_are_steps() {
        let mut app = demo_app();
        let n = app.cuts.len();
        app.add_cut(inside_second_track(&app));
        assert_eq!(app.cuts.len(), n + 1);
        app.undo();
        assert_eq!(app.cuts.len(), n, "the split is taken back");
        app.redo();
        assert_eq!(app.cuts.len(), n + 1, "and comes back");
        // The new track is selected: joining it with the previous one removes the cut.
        let i = app.selected.unwrap();
        app.join_with_previous(i);
        assert_eq!(app.cuts.len(), n);
        app.undo();
        assert_eq!(app.toast.as_ref().unwrap().text, format!("Undone: Tracks {:02} and {:02} joined", i, i + 1));
        assert_eq!(app.cuts.len(), n + 1);
    }

    #[test]
    fn undo_of_a_new_detection_bring_the_hand_edits_back() {
        let mut app = demo_app();
        let n = app.cuts.len();
        let t = inside_second_track(&app);
        app.add_cut(t);
        let old = app.settings.clone();
        app.settings.sensitivity += 0.1;
        app.redetect("Detected again");
        assert_eq!(app.cuts.len(), n, "the detection knows nothing of the hand-set cut");
        assert!(!app.edited);

        app.undo();
        assert_eq!(app.cuts.len(), n + 1, "the hand-set cut is back");
        assert_eq!(app.cuts.iter().find(|c| c.manual).map(|c| c.pos), Some(t));
        assert!(app.edited);
        assert!(app.settings == old, "the settings of that state are back too, so nothing detects again on its own");
        assert!(app.applied == old);
        app.redo();
        assert_eq!(app.cuts.len(), n);
    }

    #[test]
    fn many_automatic_detections_from_one_slider_drag_are_one_step() {
        let mut app = demo_app();
        let before = app.slices().iter().map(|r| r.0).collect::<Vec<_>>();
        app.settings.min_gap += 0.3;
        app.sync_detection();
        app.settings.min_gap += 0.3;
        app.sync_detection();
        app.settings.min_gap += 0.3;
        app.sync_detection();
        app.undo();
        assert_eq!(app.slices().iter().map(|r| r.0).collect::<Vec<_>>(), before, "one undo goes back to before the slider");
        assert!(!app.history.can_undo());
    }

    #[test]
    fn putting_a_dragged_flag_back_is_no_step() {
        let mut app = demo_app();
        let p = app.slices()[2].0;
        app.set_start(2, Some(p + 0.5));
        app.edited = true;
        app.set_start(2, Some(p));
        app.record_drag("Start flag of track 03 moved");
        assert!(!app.history.can_undo(), "the flag is where it was");
        assert!(!app.edited, "and nothing counts as edited");
    }

    #[test]
    fn titles_are_steps_too_and_a_change_after_undo_drops_the_redo_steps() {
        let mut app = demo_app();
        app.titles[1].push_str(" (live)");
        app.record("Title of track 02 changed");
        app.undo();
        assert!(!app.titles[1].ends_with(" (live)"));

        let n = app.cuts.len();
        let (s, e) = app.slices()[1];
        app.add_cut(s + (e - s) * 0.3);
        app.undo();
        app.add_cut(s + (e - s) * 0.6);
        assert!(!app.history.can_redo(), "the undone split gives way to the new one");
        assert_eq!(app.cuts.len(), n + 1);
        app.undo();
        assert_eq!(app.cuts.len(), n);
    }
}
