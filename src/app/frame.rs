//! The window's frame: top bar, tool strip, side panel, footer with the output meter, the
//! empty start and the dialogs; and the two kinds of message. A plain result is a toast
//! over the waveform; a failure, or a result the person must act on, is a problem that
//! stays until it is solved, dismissed or replaced.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use eframe::egui::{self, Align, Layout, Margin, Rect, Ui, UiBuilder, Vec2};

use super::dialogs::Dialog;
use super::save::{Leave, OnDisk};
use super::{SlicerApp, fmt_time};
use crate::ui::icons;
use crate::ui::theme::{self, metric, space};
use crate::ui::widgets::{self as w, Kind};

pub(super) use crate::ui::widgets::Dot;

const TOAST_S: f64 = 3.5;
/// The longest toast, in characters.
pub(super) const TOAST_CHARS: usize = 40;
/// The name of the Save button.
const SAVE: &str = "Save cut list";
const NO_OUTPUT: &str = "No sound output found";
pub(super) const EXPORT_FIX: &str = "Check the target folder and free space, then export again.";
/// The lower end of the output meter.
const METER_FLOOR_DB: f32 = -48.0;
/// How fast the meter falls.
const METER_FALL_DB_S: f32 = 30.0;

/// The tool whose panel is open.
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub(super) enum Tool {
    Split,
    Repair,
    Titles,
    Info,
}

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Tool::Split => "Split",
            Tool::Repair => "Repair",
            Tool::Titles => "Titles",
            Tool::Info => "File info",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Tool::Split => icons::SPLIT,
            Tool::Repair => icons::REPAIR,
            Tool::Titles => icons::TAGS,
            Tool::Info => icons::INFO,
        }
    }
}

/// The output level as the footer shows it.
pub(super) struct Meter {
    /// Left and right in dB, falling after a peak.
    pub db: [f32; 2],
    /// It played in the last frame: what was sent since is still to be read.
    pub live: bool,
    /// Full scale was reached; stays until clicked.
    pub clipped: bool,
}

impl Default for Meter {
    fn default() -> Self {
        Self { db: [METER_FLOOR_DB; 2], live: false, clipped: false }
    }
}

impl Meter {
    /// Takes the peaks of the last `dt` seconds (1.0 is full scale).
    pub fn read(&mut self, peaks: [f32; 2], dt: f32) {
        for (shown, peak) in self.db.iter_mut().zip(peaks) {
            *shown = (20.0 * peak.log10()).max(*shown - METER_FALL_DB_S * dt).max(METER_FLOOR_DB);
            self.clipped |= peak >= 1.0;
        }
    }

    /// Whether a level is still on its way down.
    pub fn moving(&self) -> bool {
        self.db.iter().any(|db| *db > METER_FLOOR_DB)
    }
}

pub(super) struct Toast {
    pub text: String,
    /// When it was first drawn (egui's time).
    since: Option<f64>,
}

/// What a problem is about: decides what solves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum About {
    Open,
    Output,
    Playback,
    Browser,
    /// An export that was refused before it ran.
    Export,
    /// An export that ran and stopped: it stays until dismissed or until the next export
    /// succeeds.
    ExportRun,
    /// Files of the side that were not saved.
    Save,
    Faults,
    Names,
    Time,
    /// A release that could not be loaded.
    Release,
    /// No repeat was found to fit the fault with these edges.
    Repeat { start: f64, end: f64 },
}

/// What went wrong and what to do about it.
pub(super) struct Problem {
    pub about: About,
    pub what: String,
    pub fix: String,
    /// What the system said, for the tooltip; it may hold a full path.
    pub cause: String,
    /// The side that ffmpeg would open: the bar offers to get and to choose it.
    pub needs_ffmpeg: Option<PathBuf>,
}

impl SlicerApp {
    // ------------------------------------------------------------------ messages

    /// Shows a result for a few seconds; a longer text is cut.
    pub(super) fn toast(&mut self, text: impl Into<String>) {
        let mut text = text.into();
        if text.chars().count() > TOAST_CHARS {
            text = text.chars().take(TOAST_CHARS - 1).chain(['…']).collect();
        }
        self.toast = Some(Toast { text, since: None });
    }

    /// Shows a problem in place of the one before.
    pub(super) fn report(&mut self, about: About, what: impl Into<String>, fix: impl Into<String>) -> &mut Problem {
        // A stopped export steps back behind what comes after it.
        if about == About::ExportRun {
            self.export_held = None;
        } else if self.problem.as_ref().is_some_and(|p| p.about == About::ExportRun) {
            self.export_held = self.problem.take();
        }
        self.problem.insert(Problem { about, what: what.into(), fix: fix.into(), cause: String::new(), needs_ffmpeg: None })
    }

    /// Removes the problem about `about`, now that it is solved.
    pub(super) fn solved(&mut self, about: About) {
        self.problem.take_if(|p| p.about == about);
        self.export_held.take_if(|p| p.about == about);
    }

    pub(super) fn problem_bar(&mut self, ui: &mut Ui) {
        // Taken from the player, so that a dismissed one comes back with the next Play only.
        if let Some(e) = self.player.error.take() {
            if e == NO_OUTPUT {
                self.report(About::Output, e, "Connect a device, then press Play.");
            } else {
                self.report(About::Playback, "Can't play the recording", "Check the sound device, then press Play.").cause = e;
            }
        } else if self.player.is_playing() {
            self.solved(About::Output);
            self.solved(About::Playback);
        }
        // A changed (or removed) fault has other edges than the one that did not fit.
        let faults = &self.faults;
        self.problem.take_if(|p| {
            matches!(p.about, About::Repeat { start, end } if !faults.iter().any(|f| f.start == start && f.end == end))
        });
        if self.problem.is_none() {
            self.problem = self.export_held.take();
        }
        let Some(p) = &self.problem else { return };
        let actions: &[(&str, &str)] =
            if p.needs_ffmpeg.is_some() { &[("Get ffmpeg", "Open the guide with the download"), ("Choose ffmpeg…", "Choose ffmpeg.exe and open the recording again")] } else { &[] };
        let (mut dismissed, mut clicked) = (false, None);
        egui::Panel::top("problem")
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| (dismissed, clicked) = w::problem_bar(ui, &p.what, &p.fix, &p.cause, actions));
        if dismissed {
            self.problem = None;
            ui.ctx().request_repaint();
        }
        match clicked {
            Some(0) => self.open_link(crate::update::FFMPEG_GUIDE),
            Some(_) => self.choose_ffmpeg_and_open(ui.ctx()),
            None => {}
        }
    }

    /// Takes the ffmpeg the person picks, remembers it and opens the side that needed it.
    fn choose_ffmpeg_and_open(&mut self, ctx: &egui::Context) {
        let Some(side) = self.problem.as_ref().and_then(|p| p.needs_ffmpeg.clone()) else { return };
        let Some(exe) = (self.system.pick_ffmpeg)() else { return };
        let failed = if !(self.system.is_ffmpeg)(&exe) {
            Some(("This is not ffmpeg", "Choose the file ffmpeg.exe.", exe.display().to_string()))
        } else {
            crate::ffmpeg::remember(&exe).err().map(|e| ("ffmpeg choice not saved", "Try again.", e.to_string()))
        };
        if let Some((what, fix, cause)) = failed {
            let p = self.report(About::Open, what, fix);
            p.cause = cause;
            p.needs_ffmpeg = Some(side);
            return;
        }
        self.ffmpeg = Some(exe);
        self.solved(About::Open);
        self.leave(ctx, Leave::Open(side));
    }

    /// The toast over `lane`, the space of the waveform, until its time is up.
    pub(super) fn show_toast(&mut self, ctx: &egui::Context, lane: Rect) {
        let now = ctx.input(|i| i.time);
        let Some(t) = &mut self.toast else { return };
        let left = *t.since.get_or_insert(now) + TOAST_S - now;
        if left <= 0.0 {
            self.toast = None;
            return;
        }
        // Clear of the track names along the lower edge of the waveform.
        w::toast(ctx, lane.center_bottom() - egui::vec2(0.0, metric::ROW_H + space::M), &t.text);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
    }

    // ------------------------------------------------------------------ top bar

    /// `Open…` and the name, the transport in the middle, then undo, redo, export,
    /// settings and Save. In a narrow window the name gives way first.
    pub(super) fn top_bar(&mut self, ui: &mut Ui) {
        egui::Panel::top("top")
            .resizable(false)
            .exact_size(metric::TOP_H)
            .frame(theme::chrome(Margin::symmetric(space::S as i8, 0)))
            .show(ui, |ui| self.top_bar_content(ui));
    }

    fn top_bar_content(&mut self, ui: &mut Ui) {
        const TIME_W: f32 = 148.0;
        /// `Open…` and a few letters of the name.
        const LEFT_MIN: f32 = 104.0;
        /// `Open…` alone.
        const OPEN_W: f32 = 80.0;
        /// Below this width the gap before Undo is as small as the others.
        const TIGHT_W: f32 = 800.0;
        let bar = ui.available_rect_before_wrap();
        ui.allocate_rect(bar, egui::Sense::hover());
        let has = self.audio.is_some();
        let closed = (!has).then_some("Open a recording first");
        // What changes or saves the side rests while another one is opening.
        let opening = self.loading.is_some().then_some("A recording is opening");
        let held = closed.or(opening);

        // The right group: its places are taken from the right edge, but the buttons are
        // drawn in reading order, which is the order of Tab.
        let narrow = ui.ctx().content_rect().width() < metric::NARROW_WINDOW;
        let export = self.export_job.as_ref().map(|job| {
            let job = job.lock().unwrap();
            let text = format!("Exporting {} of {}", (job.done + 1).min(job.total), job.total);
            let share = (!narrow).then(|| job.done as f32 / job.total.max(1) as f32);
            (text, share, job.cancel.load(Ordering::Relaxed))
        });
        let export_w = match &export {
            Some((text, share, _)) => w::bar_progress_width(ui, text, share.is_some()),
            None => w::button_width(ui, "Export…"),
        };
        let before_undo = if ui.ctx().content_rect().width() < TIGHT_W { space::XS } else { space::L };
        let mut end = bar.right();
        let mut slot = |width: f32, gap: f32| {
            end -= gap;
            let rect = Rect::from_min_max(egui::pos2(end - width, bar.top()), egui::pos2(end, bar.bottom()));
            end -= width;
            rect
        };
        // Named in full where there is room: a bare Save would promise the songs.
        let save_text = if ui.ctx().content_rect().width() < TIGHT_W { "Save" } else { SAVE };
        let save_at = slot(w::save_button_width(ui, save_text), 0.0);
        let settings_at = slot(metric::BUTTON_L, space::XS + space::S);
        let export_at = slot(export_w, space::XS);
        let redo_at = slot(metric::BUTTON_L, space::XS + before_undo);
        let undo_at = slot(metric::BUTTON_L, space::XS);
        let right_edge = undo_at.left();

        // The transport is in the middle of the window as long as there is room.
        let (position, length) = if has {
            (fmt_time(self.player.position()), fmt_time(self.duration()))
        } else {
            ("–:––.––".to_string(), "–:––.––".to_string())
        };
        // Where even a short name leaves too little room, the length goes below the
        // playhead and the name can give all of its room.
        let name_w = self.audio.as_ref().map_or(0.0, |a| w::side_name_room(ui, &a.name));
        let wanted = LEFT_MIN.max(OPEN_W + space::S + name_w + space::M);
        let tight = right_edge - space::M - (2.0 * (metric::BUTTON_L + space::XS) + TIME_W) < bar.left() + wanted;
        let (time_w, left_min) = if tight {
            (w::stacked_time_width(ui, &position, &length) + space::XS, OPEN_W)
        } else {
            (TIME_W, wanted)
        };
        let transport_w = 2.0 * (metric::BUTTON_L + space::XS) + time_w;
        let x = (bar.center().x - transport_w / 2.0).min(right_edge - space::M - transport_w).max(bar.left() + left_min);
        let middle = Rect::from_min_max(egui::pos2(x, bar.top()), egui::pos2(x + transport_w, bar.bottom()));
        let room = Rect::from_min_max(bar.min, egui::pos2(x - space::M, bar.bottom()));
        // Drawn first: `Open…` leads the reading order.
        let mut left = ui.new_child(UiBuilder::new().id_salt("top_left").max_rect(room).layout(Layout::left_to_right(Align::Center)));
        if w::button(&mut left, Kind::Secondary, "Open…", "Open a vinyl recording", None).clicked() {
            self.leave(left.ctx(), Leave::Pick);
        }
        let name_fits = room.width() - OPEN_W >= 16.0;
        if let Some(a) = self.audio.as_ref().filter(|_| name_fits) {
            w::side_name(&mut left, &a.name);
        }
        let mut transport = ui.new_child(UiBuilder::new().id_salt("top_transport").max_rect(middle).layout(Layout::left_to_right(Align::Center)));
        transport.spacing_mut().item_spacing.x = space::XS;
        if w::icon_button(&mut transport, icons::TO_START, "Go to music start", "Go to music start (Home)", closed).clicked() {
            self.player.seek(self.side_start);
        }
        let (icon, name, tip) = if self.player.is_playing() { (icons::PAUSE, "Pause", "Pause (Space)") } else { (icons::PLAY, "Play", "Play (Space)") };
        if w::icon_button(&mut transport, icon, name, tip, closed).clicked() {
            self.player.toggle();
        }
        w::time_display(&mut transport, &position, &length, time_w);

        let part = |ui: &mut Ui, name: &str, rect: Rect| {
            ui.new_child(UiBuilder::new().scope_id(egui::Id::unique(("top", name))).max_rect(rect).layout(Layout::right_to_left(Align::Center)))
        };
        let why = held.or((!self.history.can_undo()).then_some("Nothing to undo"));
        if w::icon_button(&mut part(ui, "undo", undo_at), icons::UNDO, "Undo", "Undo (Ctrl+Z)", why).clicked() {
            self.undo();
        }
        let why = held.or((!self.history.can_redo()).then_some("Nothing to redo"));
        if w::icon_button(&mut part(ui, "redo", redo_at), icons::REDO_STEP, "Redo", "Redo (Ctrl+Y)", why).clicked() {
            self.redo();
        }
        // A running export stands where it was started.
        let mut at = part(ui, "export", export_at);
        at.spacing_mut().item_spacing.x = space::XS;
        if let Some((text, share, canceled)) = export {
            let why = canceled.then_some("The export is stopping");
            if w::bar_progress(&mut at, &text, "One export at a time", share, "Cancel export", why) {
                self.cancel_export();
            }
        } else if w::button(&mut at, Kind::Secondary, "Export…", "Export one file per track", held).clicked() {
            self.dialog = Some(Dialog::Export);
        }
        let (name, dot) = match self.updates.announced() {
            Some(r) => (format!("Settings, version {} available", r.version), Some(Dot::Changed)),
            None => ("Settings".to_string(), None),
        };
        if w::dot_button(&mut part(ui, "settings", settings_at), icons::SETTINGS, &name, dot, None).clicked() {
            self.dialog = Some(Dialog::Settings);
        }
        let no_file = held.or((self.side_path().is_none()).then_some("The demo recording can't be saved"));
        let why = no_file.or(self.no_kind());
        let mut at = part(ui, "save", save_at);
        let (save, options) = w::save_button(&mut at, save_text, SAVE, self.save_is_due(), "Save cut list, titles and fault list, no audio", "Save options", why, no_file);
        if save.clicked() {
            self.save(at.ctx(), None);
        }
        let open = std::mem::take(&mut self.open_save_menu).then_some(egui::SetOpenCommand::Bool(true));
        let mut menu = egui::Popup::menu(&options).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        if open.is_some() {
            menu = menu.open_memory(open);
        }
        menu.show(|ui| self.save_menu(ui));
    }

    /// The file types Save writes beside the titles file.
    fn save_menu(&mut self, ui: &mut Ui) {
        ui.set_width(200.0);
        let chosen = |app: &Self| (app.sidecar.cue, app.sidecar.markers, app.sidecar.llc, app.save_faults_too);
        let before = chosen(self);
        w::note(ui, "Text files next to the audio");
        w::checkbox(ui, &mut self.sidecar.cue, "CUE sheet", "", None);
        w::checkbox(ui, &mut self.sidecar.markers, "RX marker list", "", None);
        w::checkbox(ui, &mut self.sidecar.llc, "LosslessCut project", "", None);
        w::checkbox(ui, &mut self.save_faults_too, "Fault list", "", None);
        if chosen(self) != before {
            self.on_disk = self.compare_files();
        }
    }

    // ------------------------------------------------------------------ strip and panel

    pub(super) fn toggle_tool(&mut self, t: Tool) {
        self.tool = if self.tool == Some(t) { None } else { Some(t) };
    }

    /// What the strip says about a tool: something missing, or changed by it.
    pub(super) fn tool_dot(&self, t: Tool) -> Option<Dot> {
        self.audio.as_ref()?;
        let changed = match t {
            Tool::Split => {
                if self.missing_pauses().is_some() {
                    return Some(Dot::Bad);
                }
                // Saved cuts alone are no change by this tool.
                if self.from_saved {
                    self.split_waits()
                } else {
                    self.edited || self.settings != self.opened_settings
                }
            }
            Tool::Repair => self.faults.iter().any(|f| f.remove),
            Tool::Titles => match &self.discogs {
                Some(d) if d.side.is_none() => return Some(Dot::Bad),
                release => release.is_some(),
            },
            Tool::Info => false,
        };
        changed.then_some(Dot::Changed)
    }

    pub(super) fn strip(&mut self, ui: &mut Ui) {
        egui::Panel::right("strip")
            .resizable(false)
            .exact_size(metric::STRIP_W)
            .frame(theme::chrome(Margin::symmetric(0, space::S as i8)))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = space::XS;
                    for tool in [Tool::Split, Tool::Repair, Tool::Titles] {
                        self.strip_tool(ui, tool);
                    }
                    ui.with_layout(Layout::bottom_up(Align::Center), |ui| self.strip_tool(ui, Tool::Info));
                });
            });
    }

    fn strip_tool(&mut self, ui: &mut Ui, tool: Tool) {
        let dot = self.tool_dot(tool);
        let name = match dot {
            Some(Dot::Bad) if tool == Tool::Titles => format!("{}, release not used", tool.name()),
            Some(Dot::Bad) => format!("{}, cuts missing", tool.name()),
            Some(Dot::Changed) => format!("{}, changed", tool.name()),
            None => tool.name().to_string(),
        };
        let why = self.audio.is_none().then_some("Open a recording first");
        let on = self.audio.is_some() && self.tool == Some(tool);
        let r = w::strip_button(ui, tool.icon(), &name, on, dot, why);
        if r.clicked() {
            // A field being typed in is left now, not lost with its panel.
            ui.memory_mut(|m| {
                if let Some(field) = m.focused().filter(|f| *f != r.id) {
                    m.surrender_focus(field);
                }
            });
            self.tool_clicked = Some(tool);
            ui.ctx().request_repaint();
        }
    }

    /// The panel of the chosen tool, once a side is open.
    pub(super) fn panel(&mut self, ui: &mut Ui) {
        let Some(tool) = self.tool.filter(|_| self.audio.is_some()) else { return };
        egui::Panel::right("panel")
            .resizable(false)
            .exact_size(metric::PANEL_W)
            .frame(theme::chrome(Margin::ZERO))
            .show(ui, |ui| {
                let header = Margin { left: metric::PANEL_X as i8, right: space::M as i8, top: space::S as i8, bottom: 0 };
                if self.loading.is_some() {
                    ui.disable();
                }
                egui::Frame::new().inner_margin(header).show(ui, |ui| {
                    w::panel_header(ui, tool.name(), |ui| match tool {
                        Tool::Split => self.split_icons(ui),
                        Tool::Repair => self.repair_icons(ui),
                        Tool::Titles => self.titles_icons(ui),
                        Tool::Info => {}
                    });
                });
                match tool {
                    Tool::Split => self.split_panel(ui),
                    Tool::Repair => self.repair_panel(ui),
                    Tool::Titles => self.titles_panel(ui),
                    Tool::Info => scroll_body(ui, tool, |ui| self.info_panel(ui)),
                }
            });
    }

    /// A panel with its main action: what `body` draws and `action` as the last
    /// section. In a window under 900 high the body scrolls and the last section stays
    /// at the bottom. `body` returns whether it drew anything.
    pub(super) fn panel_with_action(
        &mut self,
        ui: &mut Ui,
        tool: Tool,
        body: impl FnOnce(&mut Self, &mut Ui) -> bool,
        action: impl FnOnce(&mut Self, &mut Ui),
    ) {
        if ui.ctx().content_rect().height() < metric::SHORT_WINDOW {
            // The body is drawn first, so that Tab reaches it first; the pinned part is
            // as high as it was in the frame before.
            let key = egui::Id::unique(("panel_action_h", tool));
            let height = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(96.0);
            let mut above = ui.available_rect_before_wrap();
            above.max.y -= height;
            scroll_body(&mut ui.new_child(UiBuilder::new().id_salt("panel_body").max_rect(above)), tool, |ui| {
                body(self, ui);
            });
            let pinned = egui::Panel::bottom(("panel_action", tool))
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::NONE.inner_margin(body_margin(0)))
                .show(ui, |ui| {
                    ui.set_width(metric::PANEL_W - 2.0 * metric::PANEL_X);
                    ui.push_id(tool, |ui| w::section(ui, false, None, |ui| action(self, ui)));
                });
            let shown = pinned.response.rect.height();
            if shown != height {
                ui.data_mut(|d| d.insert_temp(key, shown));
                ui.ctx().request_discard("the pinned part has another height");
            }
        } else {
            scroll_body(ui, tool, |ui| {
                let first = !body(self, ui);
                w::section(ui, first, None, |ui| action(self, ui));
            });
        }
    }

    // ------------------------------------------------------------------ footer

    /// State only: format and output level, what can be undone, the view.
    pub(super) fn footer(&mut self, ui: &mut Ui) {
        egui::Panel::bottom("footer")
            .resizable(false)
            .exact_size(metric::FOOT_H)
            .frame(theme::chrome(Margin { left: space::M as i8, right: space::S as i8, top: 0, bottom: 0 }))
            .show(ui, |ui| self.footer_content(ui));
    }

    fn footer_content(&mut self, ui: &mut Ui) {
        /// The clip light, the meter's value and the gaps around them and the save state.
        const BESIDE_METER: f32 = 34.0 + 48.0 + 3.0 * space::M;
        const FORMAT_W: f32 = 168.0;
        let bar = ui.available_rect_before_wrap();
        ui.allocate_rect(bar, egui::Sense::hover());
        let narrow = ui.ctx().content_rect().width() < metric::NARROW_WINDOW;

        // Drawn last, in the order of Tab; its width is known beforehand.
        let slider_w = if narrow { 64.0 } else { 96.0 };
        let views_w = w::button_width(ui, "Wave") + slider_w + w::button_width(ui, "Spectrum") + 3.0 * metric::BUTTON_L + 36.0 + space::S + 6.0 * space::XS;
        let right_edge = bar.right() - views_w;

        let room = Rect::from_min_max(bar.min, egui::pos2(right_edge - space::M, bar.bottom()));
        let mut left = ui.new_child(UiBuilder::new().id_salt("foot_left").max_rect(room).layout(Layout::left_to_right(Align::Center)));
        left.spacing_mut().item_spacing.x = space::M;
        let mut format_w = 0.0;
        if !narrow {
            format_w = FORMAT_W;
            let text = self.audio.as_ref().map(|a| format_text(a.rate, a.bits, a.channels)).unwrap_or_default();
            left.allocate_ui_with_layout(Vec2::new(FORMAT_W, metric::BUTTON_H), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(FORMAT_W);
                w::footer_text(ui, &text);
            });
        }
        let mut state = self.save_state();
        // Where the text would run into the view controls it is short, with the whole as
        // tooltip.
        let mut listed = String::new();
        let free = room.width() - format_w - BESIDE_METER - 48.0;
        if w::footer_width(&left, &state) > free {
            let short = match state.as_str() {
                s if s.starts_with("Unsaved") => Some("Unsaved"),
                "Saved files differ" => Some("Files differ"),
                "No cut list chosen" => Some("No cut list"),
                _ => None,
            };
            if let Some(short) = short {
                listed = std::mem::replace(&mut state, short.into());
            }
        }
        let state_w = w::footer_width(&left, &state).max(80.0);
        let width = (room.width() - format_w - BESIDE_METER - state_w).clamp(48.0, 192.0);
        w::meter(&mut left, self.meter.db, METER_FLOOR_DB, width);
        if w::clip_light(&mut left, self.meter.clipped).clicked() {
            self.meter.clipped = false;
        }

        if !state.is_empty() {
            let rest = Rect::from_min_max(egui::pos2(left.min_rect().right() + space::M, bar.top()), room.max);
            let middle = Rect::from_center_size(bar.center(), Vec2::new(state_w, bar.height()));
            // In the middle of the window, or of what is left of it.
            let at = if rest.contains_rect(middle) { middle } else { rest };
            let mut ui = ui.new_child(UiBuilder::new().id_salt("foot_state").max_rect(at).layout(Layout::centered_and_justified(egui::Direction::LeftToRight)));
            let shown = w::footer_text(&mut ui, &state);
            if !listed.is_empty() {
                w::pointer_tip(shown, &listed);
            }
        }

        let views = Rect::from_min_max(egui::pos2(right_edge, bar.top()), bar.max);
        let mut right = ui.new_child(UiBuilder::new().id_salt("foot_right").max_rect(views).layout(Layout::left_to_right(Align::Center)));
        right.spacing_mut().item_spacing.x = space::XS;
        self.view_controls(&mut right, slider_w);
    }

    /// Whether something would be lost without Save: the button is blue then. Files that hold
    /// something else, perhaps better cuts, do not ask to be replaced.
    fn save_is_due(&self) -> bool {
        self.side_path().is_some() && (!self.unsaved().is_empty() || (self.cuts_kind() && self.on_disk == OnDisk::Missing))
    }

    /// What the footer says about saving. The demo side only knows whether anything was
    /// changed.
    fn save_state(&self) -> String {
        if self.audio.is_none() {
            return String::new();
        }
        if self.side_path().is_none() {
            return if self.history.can_undo() { String::new() } else { "No changes".into() };
        }
        let unsaved = self.unsaved();
        if !unsaved.is_empty() {
            return format!("Unsaved: {}", unsaved.join(", "));
        }
        match self.on_disk {
            _ if !self.cuts_kind() => "No cut list chosen",
            OnDisk::Missing => "Not saved yet",
            OnDisk::Same => "Saved",
            OnDisk::Differs => "Saved files differ",
        }
        .into()
    }

    /// The slider from the waveform to the spectrum, then zoom and fit.
    fn view_controls(&mut self, ui: &mut Ui, slider_w: f32) {
        let has = self.audio.is_some();
        let dur = self.duration();
        let whole = has && self.view_len >= dur - 1e-6;
        let closed = (!has).then_some("Open a recording first");
        let out = closed.or(whole.then_some("The whole recording is showing"));
        let mid = self.view_start + self.view_len / 2.0;
        ui.add_enabled_ui(has, |ui| {
            if w::button(ui, Kind::Quiet, "Wave", "Waveform only", None).clicked() {
                self.spectro_mix = 0.0;
                self.save_window();
            }
            let r = w::mix_slider(ui, &mut self.spectro_mix, slider_w);
            // Released, clicked or stepped with a key; not on every step of a drag.
            if r.drag_stopped() || r.clicked() || (r.changed() && !ui.input(|i| i.pointer.any_down())) {
                self.save_window();
            }
            if w::button(ui, Kind::Quiet, "Spectrum", "Spectrum only", None).clicked() {
                self.spectro_mix = 1.0;
                self.save_window();
            }
        });
        ui.add_space(space::S);
        if w::icon_button(ui, icons::ZOOM_OUT, "Zoom out", "Zoom out, or use the mouse wheel", out).clicked() {
            self.zoom_at(mid, 2.0);
        }
        let factor = if has { zoom_text(dur / self.view_len) } else { String::new() };
        w::footer_value(ui, &factor, 36.0);
        if w::icon_button(ui, icons::ZOOM_IN, "Zoom in", "Zoom in, or use the mouse wheel", closed).clicked() {
            self.zoom_at(mid, 0.5);
        }
        if w::icon_button(ui, icons::FIT, "Show all", "Show all of the recording", out).clicked() {
            self.show_range(0.0, dur);
        }
    }

    // ------------------------------------------------------------------ empty start

    /// Where the waveform will be: how to open a side, or that one is opening.
    pub(super) fn start_screen(&mut self, ui: &mut Ui) {
        let full = ui.available_rect_before_wrap();
        let size = Vec2::new(440.0, 128.0).min(full.size());
        let block = Rect::from_center_size(full.center(), size);
        ui.scope_builder(UiBuilder::new().max_rect(block).layout(Layout::top_down(Align::Center)), |ui| {
            if self.loading.is_some() {
                ui.heading("Opening recording");
                ui.add(egui::Spinner::new());
                ui.add_space(space::S);
                if w::button(ui, Kind::Secondary, "Cancel", "Stop opening the recording", None).clicked() {
                    // The decoder runs to its end unseen; its result is dropped.
                    self.loading = None;
                }
                return;
            }
            ui.heading("Drop a vinyl recording here");
            ui.add_space(space::S);
            if w::button(ui, Kind::Primary, "Open recording…", "WAV, FLAC, AIFF, MP3, Opus and more", None).clicked() {
                self.leave(ui.ctx(), Leave::Pick);
            }
            if w::button(ui, Kind::Secondary, "Try demo recording", "Artificial vinyl recording with crackle", None).clicked() {
                self.leave(ui.ctx(), Leave::Demo);
            }
        });
    }

}

fn body_margin(top: i8) -> Margin {
    Margin { left: metric::PANEL_X as i8, right: metric::PANEL_X as i8, top, bottom: space::L as i8 }
}

/// What lies under a panel's header, scrolling where it does not fit.
pub(super) fn scroll_body(ui: &mut Ui, tool: Tool, body: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical().id_salt(tool).auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(body_margin(space::XS as i8)).show(ui, |ui| {
            ui.set_width(metric::PANEL_W - 2.0 * metric::PANEL_X);
            ui.push_id(tool, body);
        });
    });
}

/// "44.1 kHz, 16-bit, stereo".
pub(super) fn format_text(rate: u32, bits: u32, channels: usize) -> String {
    let khz = format!("{:.3}", f64::from(rate) / 1000.0);
    let khz = khz.trim_end_matches('0').trim_end_matches('.');
    let channels = match channels {
        1 => "mono".to_string(),
        2 => "stereo".to_string(),
        n => format!("{n} channels"),
    };
    format!("{khz} kHz, {bits}-bit, {channels}")
}

/// How much closer than the whole side the view is.
fn zoom_text(factor: f64) -> String {
    if factor < 9.95 {
        let text = format!("{factor:.1}");
        format!("{}×", text.trim_end_matches(".0"))
    } else {
        format!("{factor:.0}×")
    }
}
