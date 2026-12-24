//! Save, what is unsaved, and leaving a side (another side, the demo side, closing the
//! window).
//!
//! What is unsaved is what differs from `saved`: the side as it was opened, or as far as it
//! was written since. Undo history plays no part.
//!
//! A file is replaced without asking only when nothing of the person's can get lost: it
//! holds exactly what is about to be written, or what this window wrote or read for this
//! side and nobody changed since. Everything else is asked about (`Dialog::Replace`).

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use eframe::egui;

use super::cutbar::BarAction;
use super::dialogs::Dialog;
use super::frame::About;
use super::SlicerApp;
use crate::export;
use crate::faults::{self, Fault};
use crate::saved;

const WRITE_FIX: &str = "Check that the folder of the recording can be written to, then save again.";

/// What the files of the side hold.
#[derive(Clone, Default, PartialEq)]
pub(super) struct Saved {
    slices: Vec<(f64, f64)>,
    titles: Vec<String>,
    album: String,
    faults: Vec<Fault>,
}

/// How the files beside the side compare with `Saved`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum OnDisk {
    /// No cut list is there, or some file is not and those that are hold the same.
    #[default]
    Missing,
    Same,
    /// At least one holds something else than the window took from it.
    Differs,
}

/// Where the person wants to go.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Leave {
    /// Close the window.
    Close,
    /// Pick a side to open.
    Pick,
    Open(PathBuf),
    Demo,
}

/// What goes on once replacing files is confirmed.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Then {
    /// Save, and then leave if it was on the way there.
    Save(Option<Leave>),
    Export,
}

/// A save or a leave that waits a frame, until the field being typed in has applied.
#[derive(Debug)]
pub(super) enum Pending {
    Save(Option<Leave>),
    Leave(Leave),
    /// A button of the bar for saved cuts.
    Bar(BarAction),
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Cue,
    Llc,
    Markers,
    Names,
    Faults,
}

struct SaveFile {
    path: PathBuf,
    what: What,
    text: String,
}

/// The system's file picker for a side.
pub(super) fn pick_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Open vinyl recording")
        .add_filter("Audio", &["wav", "flac", "aif", "aiff", "mp3", "ogg", "opus", "m4a", "caf", "mka", "wma"])
        .pick_file()
}

/// Whether writing `new` over `path` could lose something, `known` being the content
/// this window knows there.
pub(super) fn could_lose(path: &Path, new: &[u8], known: Option<&Vec<u8>>) -> bool {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return false,
        // Writing fails there and says so.
        Ok(m) if m.is_dir() => return false,
        _ => {}
    }
    match std::fs::read(path) {
        Ok(now) => now != new && known != Some(&now),
        // It cannot be compared: asked once.
        Err(_) => known.is_none(),
    }
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn same_time(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() < tolerance
}

fn same_faults(a: &[Fault], b: &[Fault], tolerance: f64) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            same_time(a.start, b.start, tolerance)
                && same_time(a.end, b.end, tolerance)
                && (a.kind, a.remove, a.xfade_ms, a.score) == (b.kind, b.remove, b.xfade_ms, b.score)
        })
}

/// With as many tracks as before every title counts, in its place. With another count the
/// tracks are unsaved anyway, and what counts is that no name is gone or new.
fn same_titles(a: &[String], b: &[String]) -> bool {
    if a.len() == b.len() {
        return a == b;
    }
    let named = |t: &[String]| -> Vec<String> {
        t.iter().enumerate().filter(|(i, t)| **t != placeholder(*i)).map(|(_, t)| t.clone()).collect()
    };
    named(a) == named(b)
}

/// The title of track `i` (0-based) while it has no name.
pub(super) fn placeholder(i: usize) -> String {
    format!("Track {:02}", i + 1)
}

impl SlicerApp {
    /// The file of the side; the demo side has none, so nothing of it can be saved.
    pub(super) fn side_path(&self) -> Option<PathBuf> {
        self.audio.as_ref().and_then(|a| a.path.clone())
    }

    /// The side as it is now, taken as what its files hold.
    pub(super) fn mark_saved(&mut self) {
        self.saved = self.state();
        self.on_disk = self.compare_files();
    }

    /// The side as it is now.
    fn state(&self) -> Saved {
        Saved { slices: self.slices(), titles: self.titles.clone(), album: self.album.clone(), faults: self.faults.clone() }
    }

    /// The fault list beside the side was read: its marks are saved.
    pub(super) fn saved_faults_read(&mut self) {
        self.saved.faults = self.faults.clone();
        self.on_disk = self.compare_files();
    }

    /// Times closer than this are the same: below one sample.
    fn tolerance(&self) -> f64 {
        self.audio.as_ref().map_or(0.0, |a| 0.5 / f64::from(a.rate))
    }

    /// What the files of the side do not hold: "tracks", "titles", "faults".
    pub(super) fn unsaved(&self) -> Vec<&'static str> {
        if self.side_path().is_none() {
            return Vec::new();
        }
        let tolerance = self.tolerance();
        let slices = self.slices();
        let same_slices = slices.len() == self.saved.slices.len()
            && slices.iter().zip(&self.saved.slices).all(|(a, b)| same_time(a.0, b.0, tolerance) && same_time(a.1, b.1, tolerance));
        [
            (!same_slices, "tracks"),
            (!same_titles(&self.titles, &self.saved.titles) || self.album != self.saved.album, "titles"),
            (!same_faults(&self.faults, &self.saved.faults, tolerance), "faults"),
        ]
        .into_iter()
        .filter_map(|(differs, what)| differs.then_some(what))
        .collect()
    }

    /// Why Save is off for a side that has a file.
    pub(super) fn no_kind(&self) -> Option<&'static str> {
        let c = self.sidecar;
        (!(c.cue || c.llc || c.markers || self.save_faults_too)).then_some("Choose a file type in Save options")
    }

    /// Whether a type is chosen that holds the cuts.
    pub(super) fn cuts_kind(&self) -> bool {
        let c = self.sidecar;
        c.cue || c.llc || c.markers
    }

    /// Whether `what` has to wait for the focused field to be left.
    pub(super) fn wait_for_field(&mut self, ctx: &egui::Context, what: Pending) -> bool {
        let typing = ctx.text_edit_focused();
        if typing {
            self.pending = Some(what);
            ctx.request_repaint();
        }
        typing
    }

    /// Goes to `to`, after asking about what would be lost.
    pub(super) fn leave(&mut self, ctx: &egui::Context, to: Leave) {
        // The window is on its way out.
        if self.close_after_export {
            return;
        }
        if self.wait_for_field(ctx, Pending::Leave(to.clone())) {
            return;
        }
        if self.unsaved().is_empty() {
            self.go(ctx, to);
        } else {
            self.dialog = Some(Dialog::Unsaved(to));
        }
    }

    /// Leaves without a question.
    pub(super) fn go(&mut self, ctx: &egui::Context, to: Leave) {
        // Settings are about no side: with another one they stay open, with what is typed.
        self.dialog.take_if(|d| !d.is_about_no_side() || to == Leave::Close);
        match to {
            Leave::Close => {
                self.loading = None;
                if self.export_job.is_some() {
                    // Only after `Cancel export`: the window waits until the thread has
                    // stopped and cleaned up.
                    self.cancel_export();
                    self.close_after_export = true;
                    return;
                }
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Leave::Pick => {
                if let Some(p) = (self.pick_side)() {
                    self.start_loading(p);
                }
            }
            Leave::Open(p) => self.start_loading(p),
            Leave::Demo => self.load_demo(),
        }
    }

    /// The person stays with the side: one that is still on its way is not wanted any
    /// more, as it would take what was not saved.
    pub(super) fn stay(&mut self) {
        self.dialog = None;
        self.loading = None;
    }

    /// Cancels a close request while something would be lost or an export runs, and asks:
    /// first about the export, then about the side. Called also while the window is
    /// minimized, when nothing is drawn.
    pub(super) fn guard_close(&mut self, ctx: &egui::Context) {
        // A review picture closes itself and has no side of the person.
        if !ctx.input(|i| i.viewport().close_requested()) || self.closing || self.shot.is_some() {
            return;
        }
        let exporting = self.export_job.as_ref().map(|j| j.lock().unwrap().cancel.load(Ordering::Relaxed));
        // A time still being typed is not in the side yet.
        let unsaved = self.side_path().is_some() && (!self.unsaved().is_empty() || ctx.text_edit_focused());
        if exporting.is_none() && !unsaved {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        if exporting == Some(false) {
            self.dialog = Some(Dialog::CancelExport);
            return;
        }
        let asking = matches!(self.dialog, Some(Dialog::Unsaved(_) | Dialog::Replace { then: Then::Save(Some(_)), .. }));
        if !asking {
            self.leave(ctx, Leave::Close);
        }
    }

    /// Writes the chosen cut lists, the titles file and, when chosen and there are marks
    /// (or there were), the fault list; then goes to `then`, if all is saved.
    pub(super) fn save(&mut self, ctx: &egui::Context, then: Option<Leave>) {
        if self.wait_for_field(ctx, Pending::Save(then.clone())) {
            return;
        }
        self.dialog = None;
        let Some(side) = self.side_path() else { return };
        if self.no_kind().is_some() {
            return;
        }
        let files = self.files_to_save(&side, &self.state());
        let foreign: Vec<String> = files.iter().filter(|f| self.is_foreign(f)).map(|f| name_of(&f.path)).collect();
        if !foreign.is_empty() {
            self.dialog = Some(Dialog::Replace { files: foreign, then: Then::Save(then) });
            return;
        }
        let complete = self.write(&side, files);
        let Some(to) = then else { return };
        if !complete {
            self.stay();
            return;
        }
        let left = self.unsaved();
        let Some(&first) = left.first() else {
            self.go(ctx, to);
            return;
        };
        // What was chosen does not hold everything: the side stays.
        self.stay();
        let kind = match first {
            "tracks" => "a cut list",
            "titles" => "CUE sheet",
            _ => "Fault list",
        };
        let fix = format!("Turn on {kind} in Save options, or don't save.");
        self.report(About::Save, format!("Not saved: {}", left.join(", ")), fix);
    }

    /// The files Save writes for `state`.
    fn files_to_save(&self, side: &Path, state: &Saved) -> Vec<SaveFile> {
        let slices: Vec<export::Slice> =
            state.slices.iter().zip(&state.titles).map(|(r, t)| export::Slice { start: r.0, end: r.1, title: t.clone() }).collect();
        let names = export::sidecars(side).names;
        let chosen = self.sidecar;
        let kinds = [(chosen.cue, What::Cue), (chosen.llc, What::Llc), (chosen.markers, What::Markers)];
        let mut files: Vec<SaveFile> = export::sidecar_texts(side, &state.album, &slices, chosen)
            .into_iter()
            .zip(kinds.into_iter().filter_map(|(on, what)| on.then_some(what)))
            .map(|((path, text), what)| SaveFile { path, what, text })
            .collect();
        files.push(SaveFile { path: names, what: What::Names, text: export::names_text(&state.titles) });
        // Without marks now and before there is nothing to say, and a list that could not
        // be read stays as it is.
        if self.save_faults_too && !(state.faults.is_empty() && self.saved.faults.is_empty()) {
            files.push(SaveFile { path: faults::list_path(side), what: What::Faults, text: faults::list_text(&state.faults) });
        }
        files
    }

    /// Compares the files beside the side with `saved`, not with what was edited since: an
    /// Undo leads back to that.
    pub(super) fn compare_files(&self) -> OnDisk {
        let Some(side) = self.side_path() else { return OnDisk::Missing };
        let files = self.files_to_save(&side, &self.saved);
        // Titles written by hand before the first Save are no saved cuts.
        if !files.iter().any(|f| matches!(f.what, What::Cue | What::Llc | What::Markers) && f.path.exists()) {
            return OnDisk::Missing;
        }
        let mut all = OnDisk::Same;
        for f in files {
            match std::fs::read(&f.path) {
                Ok(now) if now == f.text.as_bytes() => {}
                Ok(_) => return OnDisk::Differs,
                Err(_) => all = OnDisk::Missing,
            }
        }
        all
    }

    /// Whether replacing this file could lose something.
    fn is_foreign(&self, f: &SaveFile) -> bool {
        could_lose(&f.path, f.text.as_bytes(), self.may_replace.get(&f.path))
    }

    /// Lets this content of the file at `path` be replaced without asking.
    pub(super) fn remember_file(&mut self, path: &Path) {
        self.may_replace.insert(path.to_path_buf(), std::fs::read(path).unwrap_or_default());
    }

    /// Remembers a names file that was read, if it is a plain list with no more names than
    /// there are tracks: writing the titles then loses nothing of it.
    pub(super) fn remember_names_file(&mut self, path: &Path, text: &str) {
        let names = export::parse_track_names(text);
        if names.len() <= self.titles.len() && export::names_text(&names) == text {
            self.may_replace.insert(path.to_path_buf(), text.as_bytes().to_vec());
        }
    }

    /// What goes wrong when the side opens again:
    /// - The lists written now do not load, because a track is too short.
    /// - A list that was not written now counts, and it holds other cuts.
    fn next_opening(&self, side: &Path, written: &[What]) -> Option<(String, &'static str)> {
        if !written.iter().any(|w| matches!(w, What::Cue | What::Llc | What::Markers)) {
            return None;
        }
        let slices = self.slices();
        let c = match saved::read(side, self.duration(), slices.last()?.1) {
            saved::Found::Cuts(c) => c,
            // Without a list from now that can load, an old list is the one that does not fit.
            saved::Found::Misfit if written.iter().any(|w| matches!(w, What::Cue | What::Markers)) => {
                return Some(("Saved cuts won't load again".into(), "Make every track at least 0.2 s long."));
            }
            _ => return None,
        };
        let (kind, name, fix) = if c.from_markers {
            (What::Markers, "marker list", "Also choose RX marker list in the Save menu.")
        } else {
            (What::Cue, "CUE sheet", "Also choose CUE sheet in the Save menu.")
        };
        let other = !written.contains(&kind) && !saved::same_cuts(&c.regions, &slices);
        other.then(|| (format!("Older {name} has other cuts"), fix))
    }

    /// Writes the files, each whole or not at all, and says how it went. True when none
    /// failed. What counts as saved is what was written.
    fn write(&mut self, side: &Path, files: Vec<SaveFile>) -> bool {
        let (mut written, mut failed, mut causes) = (Vec::new(), Vec::new(), Vec::new());
        for f in files {
            match export::replace_file(&f.path, f.text.as_bytes()) {
                Ok(()) => {
                    written.push(f.what);
                    self.may_replace.insert(f.path, f.text.into_bytes());
                }
                Err(e) => {
                    failed.push((f.what, name_of(&f.path)));
                    causes.push(format!("{}: {e}", f.path.display()));
                }
            }
        }
        // The files now hold these cuts. The bar and the CUE titles are about the old ones.
        if written.iter().any(|w| matches!(w, What::Cue | What::Llc | What::Markers)) {
            self.cut_bar = None;
            self.cue_titles.clear();
        }
        let mut left_out = None;
        if failed.iter().all(|f| f.0 == What::Faults) {
            let chosen = self.sidecar;
            if chosen.cue || chosen.llc || chosen.markers {
                let mut slices = self.slices();
                // A CUE sheet holds each end as the next INDEX 00, but not the last one.
                if !(chosen.llc || chosen.markers) {
                    let was = self.saved.slices.last().map(|s| s.1);
                    let tolerance = self.tolerance();
                    if let (Some(last), Some(was)) = (slices.last_mut(), was) {
                        if !same_time(last.1, was, tolerance) {
                            last.1 = was;
                            left_out = Some(("Last track's end not saved".to_string(), "Also choose RX marker list in the Save menu."));
                        }
                    }
                }
                self.saved.slices = slices;
            }
            // What the names file gives back, which is not every title as typed.
            self.saved.titles = export::parse_track_names(&export::names_text(&self.titles));
            if let Some(i) = (0..self.titles.len()).find(|&i| self.saved.titles.get(i) != Some(&self.titles[i])) {
                let title = (format!("Title of track {} not saved", i + 1), "Type it again without a line break.");
                left_out = left_out.or(Some(title));
            }
            // Only a CUE sheet holds it.
            if chosen.cue {
                self.saved.album = self.album.clone();
            }
        }
        if written.contains(&What::Faults) {
            self.saved.faults = self.faults.clone();
            self.fault_problem = None;
            self.solved(About::Faults);
        }
        if written.contains(&What::Names) {
            self.names_file_there = true;
        }
        self.on_disk = if failed.is_empty() { OnDisk::Same } else { self.compare_files() };
        if failed.is_empty() {
            self.solved(About::Save);
            // Only one problem shows. What was not saved goes first.
            left_out = left_out.or_else(|| self.next_opening(side, &written));
            if let Some((what, fix)) = left_out {
                self.report(About::Save, what, fix);
                return false;
            }
            let s = if written.len() == 1 { "" } else { "s" };
            self.toast(format!("Saved, {} file{s}", written.len()));
            return true;
        }
        let list = faults::list_path(side);
        if failed.iter().any(|f| f.0 == What::Faults) {
            self.fault_problem = Some((format!("{} not saved", name_of(&list)), WRITE_FIX.into()));
        }
        let about = if failed.iter().all(|f| f.0 == What::Faults) { About::Faults } else { About::Save };
        let names: Vec<&str> = failed.iter().map(|f| f.1.as_str()).collect();
        let what = match names.as_slice() {
            [one] => format!("{one} not saved"),
            _ => format!("{} files not saved", names.len()),
        };
        // Each cause starts with its path, so the names are in it.
        self.report(about, what, WRITE_FIX).cause = causes.join("\n");
        false
    }
}
