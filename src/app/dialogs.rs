//! The dialog on top of the window: Export and Settings, and the three questions, before
//! replacing files, before unsaved changes are left behind and before a running export is
//! canceled.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use eframe::egui::{self, Ui};

use super::frame::About;
use super::save::{Leave, Then};
use super::{SlicerApp, is_lossy};
use crate::discogs;
use crate::export::Format;
use crate::ui::icons;
use crate::ui::widgets::{self as w, Kind};

const TOKEN_LABEL: &str = "Discogs token";
const DEVELOPER_PAGE: &str = "https://www.discogs.com/settings/developers";

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Dialog {
    Export,
    Settings,
    /// The license texts, opened from Settings. Close goes back there.
    Licenses,
    /// These files exist and may hold something of the person's.
    Replace { files: Vec<String>, then: Then },
    /// The side has unsaved changes.
    Unsaved(Leave),
    /// The window is to be closed while an export runs.
    CancelExport,
}

impl Dialog {
    /// Settings and the licenses are about no side: they stay open when another one opens.
    pub fn is_about_no_side(&self) -> bool {
        matches!(self, Dialog::Settings | Dialog::Licenses)
    }
}

/// What the Settings dialog holds until `Save settings`. It is never printed: it may hold
/// the token.
#[derive(Default)]
pub(super) struct SettingsDraft {
    /// The token as typed; None while the field is empty.
    pub token: Option<String>,
    pub remove_token: bool,
    /// A newly chosen ffmpeg.
    pub ffmpeg: Option<PathBuf>,
    /// Check for updates once a day.
    pub daily: bool,
}

/// What the dialogs ask of the system.
#[derive(Clone, Copy)]
pub(super) struct System {
    pub pick_folder: fn() -> Option<PathBuf>,
    pub pick_ffmpeg: fn() -> Option<PathBuf>,
    pub is_ffmpeg: fn(&Path) -> bool,
    /// The Discogs token, and whether it is in the user environment (removable here).
    pub read_token: fn() -> (Option<String>, bool),
    pub save_token: fn(&str) -> Result<(), String>,
    pub remove_token: fn() -> Result<(), String>,
}

impl System {
    pub fn real() -> Self {
        Self {
            pick_folder: || rfd::FileDialog::new().set_title("Target folder for the tracks").pick_folder(),
            pick_ffmpeg: || rfd::FileDialog::new().set_title("Choose ffmpeg").add_filter("ffmpeg", &["exe"]).pick_file(),
            is_ffmpeg: crate::ffmpeg::works,
            read_token: || (discogs::env_token(), discogs::user_token().is_some()),
            save_token: discogs::save_token,
            remove_token: discogs::remove_token,
        }
    }

    /// For tests: no native dialog, and the token of the person is neither read nor
    /// written.
    pub fn none() -> Self {
        Self {
            pick_folder: || None,
            pick_ffmpeg: || None,
            is_ffmpeg: |_| true,
            read_token: || (None, false),
            save_token: |_| Ok(()),
            remove_token: || Ok(()),
        }
    }
}

/// The answer to a question of two or three buttons.
#[derive(Clone, Copy)]
enum Answer {
    Yes,
    DontSave,
    Cancel,
}

/// The primary button of a dialog, named after its action, and Cancel beside it.
fn action_row(ui: &mut Ui, action: &str, tip: &str, why: Option<&str>) -> Option<Answer> {
    let r = w::button_row(ui, &[(Kind::Secondary, "Cancel", "", None), (Kind::Primary, action, tip, why)]);
    if r[1].clicked() { Some(Answer::Yes) } else { r[0].clicked().then_some(Answer::Cancel) }
}

/// Gives a dialog that has just opened the focus, on its first control: called before
/// that is drawn.
fn focus_first(ctx: &egui::Context, take: bool) {
    if take && ctx.memory(|m| m.focused().is_none()) {
        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::Next));
    }
}

/// Gives a question that has just been asked the focus, on the button that loses nothing.
fn focus_safe(safe: &egui::Response, take: bool) {
    if take {
        safe.request_focus();
    }
}

impl SlicerApp {
    pub(super) fn dialog_window(&mut self, ctx: &egui::Context) {
        // A draft lasts as long as its dialog and the licenses on top of it.
        if !self.dialog.as_ref().is_some_and(Dialog::is_about_no_side) {
            self.settings_draft = None;
            self.settings_error = None;
            // A typed token does not stay in the undo history of its field.
            w::forget_row(ctx, TOKEN_LABEL);
        }
        let kind = self.dialog.as_ref().map(std::mem::discriminant);
        // A new dialog takes the focus from the next frame on: the key that opened it
        // must not press anything in it.
        let mut take = self.focus.take;
        if kind != self.focus.dialog {
            self.focus.dialog = kind;
            self.focus.take = kind.is_some();
            take = false;
            if kind.is_some() {
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                ctx.request_repaint();
            }
        }
        let Some(dialog) = self.dialog.clone() else { return };
        match &dialog {
            Dialog::Export => self.export_dialog(ctx, take),
            Dialog::Settings => self.settings_dialog(ctx, take),
            Dialog::Licenses => {
                if w::text_modal(ctx, "Licenses", crate::licenses::text(), take) {
                    self.dialog = Some(Dialog::Settings);
                }
            }
            Dialog::Replace { files, then } => self.replace_dialog(ctx, files, then, take),
            Dialog::Unsaved(to) => self.unsaved_dialog(ctx, to, take),
            Dialog::CancelExport => self.cancel_export_dialog(ctx, take),
        }
        if take && ctx.memory(|m| m.focused().is_some()) {
            self.focus.take = false;
        }
    }

    // ------------------------------------------------------------------ export

    /// Why Export is off.
    fn export_why(&self) -> Option<&'static str> {
        let Some(a) = &self.audio else { return Some("Open a recording first") };
        if self.export_job.is_some() {
            return Some("One export at a time");
        }
        match self.format {
            Format::Copy if self.ffmpeg.is_none() => Some("Choose ffmpeg in Settings first"),
            Format::Copy if a.path.is_none() => Some("The demo recording has no file to cut"),
            _ => None,
        }
    }

    fn export_dialog(&mut self, ctx: &egui::Context, take: bool) {
        let why = self.export_why();
        let (answer, left) = w::modal(
            ctx,
            "Export",
            |ui| {
                focus_first(ui.ctx(), take);
                self.export_options(ui)
            },
            |ui| action_row(ui, "Export", "One file per track; asks before replacing files", why),
        );
        // Not when what it holds has opened another dialog.
        if self.dialog != Some(Dialog::Export) {
            return;
        }
        match answer.or((left && !self.focus.ended_typing).then_some(Answer::Cancel)) {
            Some(Answer::Yes) => self.start_export(ctx, &[]),
            Some(_) => self.dialog = None,
            None => {}
        }
    }

    fn export_options(&mut self, ui: &mut Ui) {
        let path = self.side_path();
        let original_off = if self.ffmpeg.is_none() {
            Some("Choose ffmpeg in Settings first")
        } else {
            path.is_none().then_some("The demo recording has no file to cut")
        };
        let formats = [
            (Format::Flac, "FLAC", "Lossless, compressed"),
            (Format::Wav, "WAV", "Lossless, uncompressed"),
            (Format::Copy, "Original", "Same format, not re-encoded"),
        ];
        if w::segmented_gated(ui, "Format", &mut self.format, &formats, original_off.map(|why| (Format::Copy, why))) {
            self.own_format = None;
        }

        let name = self.out_dir.as_ref().map(|d| d.file_name().unwrap_or(d.as_os_str()).to_string_lossy().into_owned());
        let full = self.out_dir.as_ref().map(|d| d.display().to_string()).unwrap_or_default();
        let name = name.unwrap_or_else(|| "Not chosen".into());
        if w::action_row(ui, "Folder", &name, &full, "Change…", "Choose the folder for the tracks") {
            if let Some(d) = (self.system.pick_folder)() {
                self.out_dir = Some(d);
                self.out_dir_chosen = true;
            }
        }

        let original = self.format == Format::Copy;
        let out = self.faults.iter().filter(|f| f.remove).count();
        let why = original.then_some("Original cuts without fades");
        w::checkbox(ui, &mut self.fades, "Fade cuts, 10 ms", "Prevents audible clicks right at the cut", why);
        let why = if original { Some("Original keeps the marked faults") } else { (out == 0).then_some("Mark a fault first") };
        w::checkbox(ui, &mut self.export_without_faults, "Leave out faults", "Cut marked faults from the tracks; the recording is kept", why);
        let why = (!self.discogs.as_ref().is_some_and(|d| d.side.is_some())).then_some("Load a release first");
        w::checkbox(ui, &mut self.discogs_tag, "Discogs tags and names", "Tag the track files and name them from Discogs", why);
        let why = why.or((!self.discogs_tag).then_some("Turn on Discogs tags and names"));
        w::checkbox(ui, &mut self.album_folder, "Album folder", "Artist \\ Artist - Year - Album", why);

        if original && out > 0 {
            let s = if out == 1 { "" } else { "s" };
            w::note(ui, &format!("Original keeps the marked fault{s}."));
        } else if !original && is_lossy(path.as_deref()) {
            w::note(ui, "Lossy source: FLAC and WAV only make bigger files.");
        }
    }

    // ------------------------------------------------------------------ settings

    fn settings_dialog(&mut self, ctx: &egui::Context, take: bool) {
        let daily = self.updates.prefs.auto;
        let mut draft = self.settings_draft.take().unwrap_or_else(|| {
            w::forget_row(ctx, TOKEN_LABEL);
            SettingsDraft { daily, ..Default::default() }
        });
        let mut licenses = false;
        let (answer, left) = w::modal(
            ctx,
            "Settings",
            |ui| {
                focus_first(ui.ctx(), take);
                self.token_row(ui, &mut draft);
                self.ffmpeg_row(ui, &mut draft);
                w::section(ui, false, Some("Updates"), |ui| self.updates_section(ui, &mut draft.daily));
                w::section(ui, false, None, |ui| {
                    if w::action_row(ui, "Licenses", "", "", "Show", "The program, its fonts and libraries") {
                        licenses = true;
                    }
                });
                if let Some((what, cause)) = &self.settings_error {
                    w::problem_with(ui, what, "Try again.", cause);
                }
            },
            |ui| action_row(ui, "Save settings", "", None),
        );
        // Esc that ended typing in the token field closes nothing.
        match answer.or((left && !self.focus.ended_typing).then_some(Answer::Cancel)) {
            Some(Answer::Yes) => {
                let typed = draft.token.is_some();
                if !self.save_settings(&mut draft) {
                    // The token was saved: the field that stays keeps nothing of it.
                    if typed && draft.token.is_none() {
                        w::forget_row(ctx, TOKEN_LABEL);
                    }
                    self.settings_draft = Some(draft);
                }
            }
            Some(_) => self.dialog = None,
            None => {
                self.settings_draft = Some(draft);
                if licenses {
                    self.dialog = Some(Dialog::Licenses);
                }
            }
        }
    }

    /// The Discogs token: saved in the Windows user environment (DISCOGS_TOKEN), the same
    /// place vinylpipe reads it from. The one that is there is never shown.
    fn token_row(&mut self, ui: &mut Ui, draft: &mut SettingsDraft) {
        let present = self.token.is_some();
        let outside = present && !self.token_in_user_env;
        let hint = match (present, draft.remove_token) {
            _ if outside => "Set outside this program",
            (_, true) => "Removed when you save",
            (true, false) => "Saved, type to replace",
            (false, false) => "Paste token",
        };
        let mut text = draft.token.clone().unwrap_or_default();
        let why = outside.then_some("Set outside this program");
        let tip = if present { "Without a token Discogs answers more slowly" } else { "" };
        w::secret_row(ui, TOKEN_LABEL, tip, hint, &mut text, why);
        draft.token = (!text.is_empty()).then_some(text);
        draft.remove_token &= draft.token.is_none();
        if !present {
            w::note(ui, "Optional: with a free token, Discogs answers faster.");
            if w::button(ui, Kind::Secondary, "Get a token", "Open the Discogs developer page", None).clicked() {
                self.open_link(DEVELOPER_PAGE);
            }
        } else if !outside {
            let (label, tip) = if draft.remove_token {
                ("Keep token", "")
            } else {
                ("Remove token", "Delete it from your Windows user environment")
            };
            if w::button(ui, Kind::Secondary, label, tip, None).clicked() {
                draft.remove_token = !draft.remove_token;
                draft.token = None;
                w::forget_row(ui.ctx(), TOKEN_LABEL);
            }
        }
    }

    fn ffmpeg_row(&mut self, ui: &mut Ui, draft: &mut SettingsDraft) {
        let path = draft.ffmpeg.as_ref().or(self.ffmpeg.as_ref());
        let name = path.map(|p| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned());
        let full = path.map(|p| p.display().to_string()).unwrap_or_default();
        let name = name.unwrap_or_else(|| "Not found".into());
        if w::action_row(ui, "ffmpeg", &name, &full, "Choose…", "For Original export, Opus and WMA") {
            if let Some(p) = (self.system.pick_ffmpeg)() {
                if (self.system.is_ffmpeg)(&p) {
                    draft.ffmpeg = Some(p);
                    self.settings_error = None;
                } else {
                    self.settings_error = Some(("This is not ffmpeg".into(), p.display().to_string()));
                }
            }
        }
    }

    /// Applies the draft. False when a part could not be saved: the dialog stays with what
    /// went wrong. Without the token nothing else is applied either.
    fn save_settings(&mut self, draft: &mut SettingsDraft) -> bool {
        let typed = draft.token.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let mut changed = false;
        self.settings_error = None;
        let token = if let Some(t) = typed {
            changed = true;
            (self.system.save_token)(t).map_err(|e| ("Token not saved", e))
        } else if draft.remove_token {
            changed = true;
            (self.system.remove_token)().map_err(|e| ("Token not removed", e))
        } else {
            Ok(())
        };
        (self.token, self.token_in_user_env) = (self.system.read_token)();
        if let Err((what, cause)) = token {
            self.settings_error = Some((what.into(), cause));
            return false;
        }
        draft.token = None;
        draft.remove_token = false;
        if let Some(p) = &draft.ffmpeg {
            match crate::ffmpeg::remember(p) {
                Ok(()) => {
                    changed = true;
                    self.ffmpeg = draft.ffmpeg.take();
                }
                Err(e) => self.settings_error = Some(("ffmpeg choice not saved".into(), e.to_string())),
            }
        }
        if draft.daily != self.updates.prefs.auto {
            self.updates.prefs.auto = draft.daily;
            match self.updates.prefs.save() {
                Ok(()) => changed = true,
                Err(e) => {
                    self.updates.prefs.auto = !draft.daily;
                    self.settings_error.get_or_insert(("Daily check not saved".into(), e.to_string()));
                }
            }
        }
        if self.settings_error.is_some() {
            return false;
        }
        self.dialog = None;
        if changed {
            self.toast("Settings saved");
        }
        true
    }

    // ------------------------------------------------------------------ questions

    fn replace_dialog(&mut self, ctx: &egui::Context, files: &[String], then: &Then, take: bool) {
        let s = if files.len() == 1 { "" } else { "s" };
        let title = format!("Replace {} file{s}?", files.len());
        let (answer, left) = w::modal(
            ctx,
            &title,
            |ui| files.iter().for_each(|f| w::line(ui, f, false)),
            |ui| {
                let r = w::button_row(ui, &[(Kind::Secondary, "Cancel", "", None), (Kind::Primary, "Replace", "", None)]);
                focus_safe(&r[0], take);
                if r[1].clicked() { Some(Answer::Yes) } else { r[0].clicked().then_some(Answer::Cancel) }
            },
        );
        match answer.or(left.then_some(Answer::Cancel)) {
            Some(Answer::Yes) => self.replace(ctx, files, then.clone()),
            Some(_) if *then == Then::Export => self.dialog = Some(Dialog::Export),
            Some(_) => self.stay(),
            None => {}
        }
    }

    /// Goes on with what asked, now that `files` may be replaced.
    fn replace(&mut self, ctx: &egui::Context, files: &[String], then: Then) {
        match then {
            Then::Save(then) => {
                if let Some(side) = self.side_path() {
                    files.iter().for_each(|f| self.remember_file(&side.with_file_name(f)));
                }
                self.save(ctx, then);
            }
            Then::Export => {
                self.dialog = Some(Dialog::Export);
                self.start_export(ctx, files);
            }
        }
    }

    fn unsaved_dialog(&mut self, ctx: &egui::Context, to: &Leave, take: bool) {
        let why = self.no_kind();
        let (answer, left) = w::modal(
            ctx,
            "Save changes to this recording?",
            |_| {},
            |ui| {
                let r = w::button_row(ui, &[
                    (Kind::Secondary, "Cancel", "", None),
                    (Kind::Secondary, "Don't save", "", None),
                    (Kind::Primary, "Save", "", why),
                ]);
                focus_safe(&r[0], take);
                r.iter().zip([Answer::Cancel, Answer::DontSave, Answer::Yes]).find_map(|(r, a)| r.clicked().then_some(a))
            },
        );
        match answer.or(left.then_some(Answer::Cancel)) {
            Some(Answer::Yes) => self.save(ctx, Some(to.clone())),
            Some(Answer::DontSave) => self.go(ctx, to.clone()),
            Some(Answer::Cancel) => self.stay(),
            None => {}
        }
    }

    fn cancel_export_dialog(&mut self, ctx: &egui::Context, take: bool) {
        let (answer, left) = w::modal(
            ctx,
            "Cancel the export?",
            |_| {},
            |ui| {
                let r = w::button_row(ui, &[(Kind::Secondary, "Keep exporting", "", None), (Kind::Primary, "Cancel export", "", None)]);
                focus_safe(&r[0], take);
                if r[1].clicked() { Some(Answer::Yes) } else { r[0].clicked().then_some(Answer::Cancel) }
            },
        );
        match answer.or(left.then_some(Answer::Cancel)) {
            Some(Answer::Yes) => {
                self.cancel_export();
                self.dialog = None;
                // On with closing; unsaved changes are asked about next.
                self.leave(ctx, Leave::Close);
            }
            Some(_) => self.dialog = None,
            None => {}
        }
    }

    pub(super) fn cancel_export(&mut self) {
        if let Some(job) = &self.export_job {
            job.lock().unwrap().cancel.store(true, Ordering::Relaxed);
        }
    }

    /// An outline over the whole window while files are dragged over it.
    pub(super) fn drop_overlay(&self, ctx: &egui::Context) {
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            w::drop_outline(ctx, &icons::label(icons::OPEN, "Drop to open the recording"));
        }
    }

    /// Reports why nothing was exported.
    pub(super) fn export_refused(&mut self, what: &str, fix: &str) {
        self.dialog = None;
        self.report(About::Export, what, fix);
    }
}
