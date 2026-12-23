//! The parts of the window around the work: for now the two kinds of message. A plain
//! result is a toast over the waveform; a failure, or a result the person must act on,
//! is a problem that stays until it is solved, dismissed or replaced.

use eframe::egui::{self, Rect, Ui};

use super::SlicerApp;
use crate::ui::theme::{metric, space};
use crate::ui::widgets as w;

const TOAST_S: f64 = 3.5;
/// The longest toast, in characters.
pub(super) const TOAST_CHARS: usize = 40;
const NO_OUTPUT: &str = "No sound output found";

pub(super) struct Toast {
    pub text: String,
    /// When it was first drawn (egui's time).
    since: Option<f64>,
}

/// What went wrong and what to do about it.
pub(super) struct Problem {
    pub what: String,
    pub fix: String,
}

impl SlicerApp {
    /// Shows a result for a few seconds; a longer text is cut.
    pub(super) fn toast(&mut self, text: impl Into<String>) {
        let mut text = text.into();
        if text.chars().count() > TOAST_CHARS {
            text = text.chars().take(TOAST_CHARS - 1).chain(['…']).collect();
        }
        self.toast = Some(Toast { text, since: None });
    }

    /// Shows a problem in place of the one before.
    pub(super) fn report(&mut self, what: impl Into<String>, fix: impl Into<String>) {
        self.problem = Some(Problem { what: what.into(), fix: fix.into() });
    }

    /// Removes the problem that begins with `what`, now that it is solved.
    pub(super) fn solved(&mut self, what: &str) {
        self.problem.take_if(|p| p.what.starts_with(what));
    }

    pub(super) fn problem_bar(&mut self, ui: &mut Ui) {
        // Taken from the player, so that a dismissed one comes back with the next Play only.
        if let Some(e) = self.player.error.take() {
            if e == NO_OUTPUT {
                self.report(e, "Connect a device, then press Play.");
            } else {
                self.report("Can't play the side", e);
            }
        } else if self.player.is_playing() {
            self.solved(NO_OUTPUT);
            self.solved("Can't play");
        }
        let Some(p) = &self.problem else { return };
        let mut dismissed = false;
        egui::Panel::top("problem")
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| dismissed = w::problem_bar(ui, &p.what, &p.fix));
        if dismissed {
            self.problem = None;
        }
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
}
