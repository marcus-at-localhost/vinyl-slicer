//! The contents of the panels and dialogs as far as they are not rebuilt yet, and the
//! drop outline. Built from the shared components in `crate::ui`.

use eframe::egui::{
    self, Align2, Button, CornerRadius, DragValue, Id, Label, RichText, Slider, Stroke, TextEdit, Ui,
};

use super::{ExportStatus, SlicerApp, is_lossy};
use crate::detect::Settings;
use crate::discogs;
use crate::export::Format;
use crate::ui::icons;
use crate::ui::theme::{self, color, space};
use crate::ui::widgets::{self as w, Kind, Tone};

impl SlicerApp {
    /// An outline over the whole window while files are dragged over it.
    pub(super) fn drop_overlay(&self, ctx: &egui::Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering {
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("drop_overlay")));
        let rect = ctx.content_rect().shrink(6.0);
        painter.rect_filled(rect, CornerRadius::same(8), theme::alpha(color::CANVAS, 0.75));
        painter.rect_stroke(rect, CornerRadius::same(8), Stroke::new(2.0, color::ACCENT), egui::StrokeKind::Inside);
        painter.text(rect.center(), Align2::CENTER_CENTER, icons::label(icons::OPEN, "Drop to open the side"), theme::title(), color::TEXT);
    }

    pub(super) fn detection_section(&mut self, ui: &mut Ui) {
        let slider_w = |ui: &mut Ui| ui.spacing_mut().slider_width = (ui.available_width() - 72.0).max(40.0);
        w::property(
            ui,
            "Track count",
            Some("If you know the track count (e.g. from Discogs), enter it here: exactly that many cuts are then placed at the clearest pauses. 0 = automatic."),
            |ui| {
                ui.add(DragValue::new(&mut self.settings.track_count).range(0..=60));
                ui.label(RichText::new(if self.settings.track_count == 0 { "automatic" } else { "fixed" }).color(color::DIM));
            },
        );
        w::property(
            ui,
            "Sensitivity",
            Some("Where the threshold sits between groove noise (0 %) and typical music level (100 %). Higher = finds dirty pauses too, but more wrong cuts in quiet passages."),
            |ui| {
                slider_w(ui);
                ui.add(Slider::new(&mut self.settings.sensitivity, 0.05..=0.75).custom_formatter(|v, _| format!("{:.0} %", v * 100.0)));
            },
        );
        w::property(ui, "Min. pause", Some("The shortest silence that counts as a pause between tracks."), |ui| {
            slider_w(ui);
            ui.add(Slider::new(&mut self.settings.min_gap, 0.25..=5.0).suffix(" s"));
        });
        w::property(ui, "Min. track", Some("The shortest length a track may have."), |ui| {
            slider_w(ui);
            ui.add(Slider::new(&mut self.settings.min_track, 5.0..=240.0).suffix(" s"));
        });
        w::property(ui, "Pre-roll", Some("How much pause is kept before the first sound of each track."), |ui| {
            slider_w(ui);
            ui.add(Slider::new(&mut self.settings.pre_roll, 0.0..=2.0).suffix(" s"));
        });
        w::property(ui, "Post-roll", Some("How much is kept after each track fades out, before the pause begins."), |ui| {
            slider_w(ui);
            ui.add(Slider::new(&mut self.settings.post_roll, 0.0..=4.0).suffix(" s"));
        });
        w::segmented(
            ui,
            "Pauses",
            &mut self.settings.gapless,
            &[(false, "Leave out", "Pauses belong to no track; CUE marks them INDEX 00"), (true, "Gapless", "Each pause stays on the track before it")],
        );
        if self.settings_pending {
            w::note(ui, "Replaces your hand-set cuts.");
        }
        ui.horizontal_wrapped(|ui| {
            let why = self.audio.is_none().then_some("Open a side first");
            if w::button(ui, Kind::Secondary, "Split again", "Find the pauses again; Undo brings the cuts back", why).clicked() {
                self.redetect("Split again");
            }
            if w::button(ui, Kind::Secondary, "Defaults", "Reset these settings; the track count stays", None).clicked() {
                let count = self.settings.track_count;
                self.settings = Settings { track_count: count, ..Settings::default() };
            }
        });
        if !self.detect_note.is_empty() {
            w::problem(ui, &self.detect_note, "");
        }
        if let Some(an) = &self.analysis {
            let (floor, music, threshold) = (an.floor_db, an.music_db, self.threshold_db);
            ui.add_space(space::XS);
            w::subheading(ui, "Result");
            let (sure, unsure, manual) = self.track_counts();
            ui.horizontal_wrapped(|ui| {
                w::status(ui, Tone::Success, &format!("{sure} sure")).on_hover_text("Tracks whose start was found after a clear pause (or the lead-in)");
                w::status(ui, if unsure > 0 { Tone::Warning } else { Tone::Neutral }, &format!("{unsure} to check"))
                    .on_hover_text("Tracks whose start pause is unclear: listen to the transition");
                if manual > 0 {
                    w::status(ui, Tone::Manual, &format!("{manual} by hand"));
                }
            });
            w::note(ui, &format!("Groove noise {floor:.0} dB · Music {music:.0} dB · Threshold {threshold:.0} dB"));
        }
    }

    // ------------------------------------------------------------------ Discogs

    pub(super) fn discogs_section(&mut self, ui: &mut Ui) {
        w::note(ui, "Track titles and tags from a Discogs release.");
        ui.add_space(space::XS);
        let busy = self.discogs_job.is_some();
        let mut load = false;
        w::property(ui, "Release", Some("The release number (e.g. 25004809) or its web address"), |ui| {
            let r = ui.add(
                TextEdit::singleline(&mut self.discogs_ref)
                    .hint_text("number or web address")
                    .desired_width((ui.available_width() - 76.0).max(60.0)),
            );
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let clicked = w::button(ui, Kind::Secondary, "Load", "Load the release", busy.then_some("A release is loading")).clicked();
            load = (clicked || enter) && !busy;
        });
        if load {
            self.start_discogs();
        }
        if busy {
            w::busy(ui, "Loading the release …");
        }
        if !self.discogs_error.is_empty() {
            w::problem(ui, &self.discogs_error, "");
        }

        let mut side_changed = false;
        let mut clear = false;
        let found = self.titles.len();
        let mut set_count = None;
        if let Some(d) = &mut self.discogs {
            ui.add_space(space::XS);
            ui.add(Label::new(RichText::new(&d.summary).color(color::TEXT)).wrap());
            if d.sides.len() > 1 || d.sides.first().is_some_and(|s| !s.0.is_empty()) {
                w::property(ui, "Side in file", Some("Which side of the release this file holds"), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = space::XS;
                        for (k, v) in &d.sides {
                            let name = if k.is_empty() { "–".to_string() } else { k.clone() };
                            if ui.add(Button::selectable(d.side == *k, format!("{name} ({})", v.len()))).clicked() && d.side != *k {
                                d.side = k.clone();
                                side_changed = true;
                            }
                        }
                        if d.sides.len() > 1 && ui.add(Button::selectable(d.side == discogs::ALL_SIDES, "all")).clicked() && d.side != discogs::ALL_SIDES {
                            d.side = discogs::ALL_SIDES.into();
                            side_changed = true;
                        }
                    });
                });
            }
            if w::button(ui, Kind::Quiet, "Remove release", "Forget the release; the titles stay as they are", None).clicked() {
                clear = true;
            }
        }
        if side_changed {
            self.apply_discogs_titles();
            self.record("Discogs side changed");
        }
        if clear {
            self.discogs = None;
            self.renumber_placeholders();
            self.record("Discogs release removed");
        }
        if let Some(n) = self.discogs_side_count() {
            if n != found {
                w::problem(ui, &format!("Discogs lists {n} tracks, {found} were found."), "");
                if w::button(ui, Kind::Secondary, &format!("Look for {n} tracks"), "Split again into this many tracks", None).clicked() {
                    set_count = Some(n);
                }
            }
            w::checkbox(ui, &mut self.discogs_tag, "Discogs tags and names", "Tag the track files and name them from Discogs", None);
            w::checkbox(ui, &mut self.album_folder, "Album folder", "Artist \\ Artist - Year - Album", None);
            egui::CollapsingHeader::new("Your tags (not on Discogs)").default_open(false).show(ui, |ui| {
                w::property(ui, "Encoded by", None, |ui| {
                    ui.add(TextEdit::singleline(&mut self.tag_opts.encoded_by).desired_width(f32::INFINITY));
                });
                w::property(ui, "Rating", None, |ui| {
                    ui.add(TextEdit::singleline(&mut self.tag_opts.rating).desired_width(48.0));
                });
            });
        }
        if let Some(n) = set_count {
            self.settings.track_count = n as u32;
            self.redetect(&format!("Detected again for {n} tracks"));
        }
        // Until the Titles panel has its own way to take titles from a file.
        ui.add_space(space::XS);
        let why = (!self.audio.as_ref().is_some_and(|a| a.path.is_some())).then_some("Only for a side opened from a file");
        if w::button(ui, Kind::Secondary, "Names from file", "Read the track names file beside the side", why).clicked() {
            self.load_names_from_side();
        }
    }

    /// The Discogs API token: saved in the Windows user environment (DISCOGS_TOKEN), the
    /// same place vinylpipe reads it from. It is shown masked only.
    pub(super) fn token_ui(&mut self, ui: &mut Ui) {
        match self.token.clone() {
            Some(tok) => {
                let mut remove = false;
                w::property(ui, "API token", Some("Read from the DISCOGS_TOKEN environment variable"), |ui| {
                    ui.label(RichText::new(icons::label(icons::KEY, &discogs::mask(&tok))).font(theme::body()).color(color::OK));
                    if self.token_in_user_env {
                        remove = w::button(ui, Kind::Secondary, "Remove", "Delete the token from your Windows user environment", None).clicked();
                    }
                });
                if !self.token_in_user_env {
                    w::note(ui, "The token is set outside this program.");
                }
                if remove {
                    self.token_msg = match discogs::remove_token() {
                        Ok(()) => "Token removed.".into(),
                        Err(e) => e,
                    };
                    self.refresh_token();
                }
            }
            None => {
                let mut save = false;
                w::property(ui, "API token", Some("Saved as DISCOGS_TOKEN in your Windows user environment, never in a project file"), |ui| {
                    let r = ui.add(
                        TextEdit::singleline(&mut self.token_input)
                            .password(true)
                            .hint_text("paste token")
                            .desired_width((ui.available_width() - 76.0).max(60.0)),
                    );
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let has = !self.token_input.trim().is_empty();
                    let clicked = w::button(ui, Kind::Secondary, "Save token", "Save the token", (!has).then_some("Paste a token first")).clicked();
                    save = (clicked || enter) && has;
                });
                if save {
                    self.token_msg = match discogs::save_token(&self.token_input) {
                        Ok(()) => {
                            self.token_input.clear();
                            "Token saved in your Windows user environment.".into()
                        }
                        Err(e) => e,
                    };
                    self.refresh_token();
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Without a token Discogs answers more slowly.").font(theme::small()).color(color::DIM));
                    ui.hyperlink_to(RichText::new("Get a token").font(theme::small()), "https://www.discogs.com/settings/developers");
                });
            }
        }
        if !self.token_msg.is_empty() {
            w::message(ui, Tone::Neutral, &self.token_msg);
        }
    }

    // ------------------------------------------------------------------ save & export

    pub(super) fn save_section(&mut self, ui: &mut Ui) {
        let has_audio = self.audio.is_some();
        let src = self.audio.as_ref().and_then(|a| a.path.clone());
        let has_file = src.is_some();

        // Cut list: describes the cuts, the audio stays untouched.
        w::subheading(ui, "Cut list");
        w::note(ui, "Saved beside the side. The audio stays untouched.");
        let mut album_edited = false;
        w::property(ui, "Artist - Album", Some("Written into the cut list as performer and album title."), |ui| {
            album_edited = ui.add(TextEdit::singleline(&mut self.album).desired_width(f32::INFINITY)).lost_focus();
        });
        if album_edited {
            self.record("Artist - Album changed");
        }
        w::checkbox(ui, &mut self.sidecar.cue, "CUE file (.cue)", "", None);
        w::checkbox(ui, &mut self.sidecar.llc, "LosslessCut project (-proj.llc)", "", None);
        w::checkbox(ui, &mut self.sidecar.markers, "RX marker list (.txt)", "", None);
        let any = self.sidecar.cue || self.sidecar.llc || self.sidecar.markers;
        let why = if !has_audio {
            "Open a side first"
        } else if !has_file {
            "The demo side has no file to save next to"
        } else {
            "Tick at least one cut list"
        };
        let tip = "Write lists and track names; asks before replacing";
        if w::button_wide(ui, Kind::Secondary, "Save cut list", tip, (!(has_file && any)).then_some(why)).clicked() {
            self.save_cut_list();
        }
        if has_audio && !has_file {
            w::note(ui, "The demo side has no file to save next to.");
        }
        match &self.cutlist_result {
            Some(Ok(m)) => {
                w::message(ui, Tone::Success, m);
            }
            Some(Err(e)) => {
                w::problem(ui, "Cut list not saved", e);
            }
            None => {}
        }

        ui.add_space(space::M);
        // Track files: one audio file per track.
        w::subheading(ui, "Track files");
        let src_ext = src.as_deref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_ascii_uppercase());
        let orig = match &src_ext {
            Some(e) => format!("Original ({e})"),
            None => "Original".into(),
        };
        let formats = [
            (Format::Flac, "FLAC", "Lossless, compressed"),
            (Format::Wav, "WAV", "Lossless, uncompressed"),
            (Format::Copy, orig.as_str(), "Same format, not re-encoded"),
        ];
        w::segmented(ui, "Format", &mut self.format, &formats);
        match self.format {
            Format::Copy => {
                w::note(ui, "No fades. Cuts snap to the format's frame grid.");
                if self.ffmpeg.is_none() {
                    w::problem(ui, "Needs ffmpeg, which was not found.", "");
                    if w::button(ui, Kind::Secondary, "Choose ffmpeg.exe…", "", None).clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("ffmpeg", &["exe"]).pick_file() {
                            crate::ffmpeg::remember(&p);
                            self.ffmpeg = crate::ffmpeg::find();
                        }
                    }
                }
                if has_audio && !has_file {
                    w::note(ui, "The demo side has no file to cut.");
                }
                let out = self.faults.iter().filter(|f| f.remove).count();
                if out > 0 {
                    w::problem(ui, &format!("Original keeps the {out} marked faults."), "Choose FLAC (lossless) or WAV to cut them out.");
                }
            }
            _ => {
                if let Some(a) = &self.audio {
                    let bits = a.export_bits();
                    w::note(ui, &format!("{bits} bit, like the source."));
                }
                if is_lossy(src.as_deref()) {
                    w::note(ui, "Lossy source: FLAC and WAV only make bigger files.");
                }
                w::checkbox(ui, &mut self.fades, "Fade cuts, 10 ms", "Prevents audible clicks right at the cut", None);
                let out = self.faults.iter().filter(|f| f.remove).count();
                if out > 0 {
                    let text = format!("Leave out faults ({out})");
                    w::checkbox(ui, &mut self.export_without_faults, &text, "Cut marked faults from the tracks; the side is kept", None);
                }
            }
        }
        w::property(ui, "Target folder", None, |ui| {
            if w::button(ui, Kind::Secondary, "Change…", "Target folder for the tracks", None).clicked() {
                if let Some(d) = rfd::FileDialog::new().set_title("Target folder for the tracks").pick_folder() {
                    self.out_dir = Some(d);
                }
            }
        });
        let folder = self.out_dir.as_ref().map(|d| d.display().to_string()).unwrap_or_else(|| "Chosen when exporting".into());
        ui.add(Label::new(RichText::new(icons::label(icons::OPEN, &folder)).font(theme::small()).color(color::DIM)).truncate())
            .on_hover_text(folder.clone());

        ui.add_space(space::XS);
        let busy = self.export_job.is_some();
        let n = self.cuts.len() + 1;
        let ext = self.format.ext(src.as_deref()).to_ascii_uppercase();
        let can = has_audio && !busy && (self.format != Format::Copy || (self.ffmpeg.is_some() && has_file));
        let why = if !has_audio {
            "Open a side first"
        } else if busy {
            "An export is running"
        } else if self.ffmpeg.is_none() {
            "Original needs ffmpeg"
        } else {
            "The demo side has no file to cut"
        };
        let label = if has_audio { format!("Export {n} tracks as {ext}") } else { "Export tracks".into() };
        if w::button_wide(ui, Kind::Primary, &label, "One file per track; asks before replacing files", (!can).then_some(why)).clicked() {
            self.start_export();
        }
        if let Some(job) = &self.export_job {
            let (done, total) = {
                let j: std::sync::MutexGuard<'_, ExportStatus> = job.lock().unwrap();
                (j.done, j.total)
            };
            ui.add(
                egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                    .desired_height(20.0)
                    .fill(color::TINT)
                    .text(RichText::new(format!("Exporting {done} of {total}")).color(color::TEXT)),
            );
        }
        match &self.export_result {
            Some(Ok((total, folder))) => {
                // The folder's own name; where it is stands in the tooltip.
                let name = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy();
                w::message(ui, Tone::Success, &format!("{total} tracks saved in {name}")).on_hover_text(folder.display().to_string());
            }
            Some(Err(e)) => {
                // What ffmpeg or the system said may name files by their full path.
                w::problem_with(ui, "Export stopped", super::frame::EXPORT_FIX, e);
            }
            None => {}
        }
    }
}
