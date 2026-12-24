//! The bar that tells what became of the saved cuts of the side.

use std::time::SystemTime;

use chrono::{Datelike, Local, TimeZone};
use eframe::egui::{self, Ui};

use super::save::Pending;
use super::SlicerApp;
use crate::saved::{self, SavedCuts};
use crate::ui::widgets as w;

/// Which bar shows. Another side replaces it.
pub(super) enum CutBar {
    /// The side has saved cuts. Text and button follow `SlicerApp::from_saved`.
    Swap(SavedCuts),
    /// No saved list fits the side.
    Misfit,
    /// No saved list can be read.
    Unreadable,
}

/// What a click on the bar asks for.
#[derive(Clone, Copy, Debug)]
pub(super) enum BarAction {
    Close,
    FindAgain,
    UseSaved,
}

impl SlicerApp {
    /// The bar above the waveform. It waits while a problem shows, so there are never two.
    pub(super) fn cut_bar(&mut self, ui: &mut Ui) {
        const FIND: (&str, &str, BarAction) = ("Find cuts again", "Find the pauses with the split settings", BarAction::FindAgain);
        const USE: (&str, &str, BarAction) = ("Use saved cuts", "Go back to the cuts in your files", BarAction::UseSaved);
        if self.problem.is_some() {
            return;
        }
        let (what, detail, action) = match &self.cut_bar {
            None => return,
            Some(CutBar::Swap(c)) if self.from_saved => ("Saved cuts loaded", saved::summary(c, Local::now()), Some(FIND)),
            Some(CutBar::Swap(_)) => {
                let n = self.cuts.len() + 1;
                ("New cuts found", format!("{n} track{}", if n == 1 { "" } else { "s" }), Some(USE))
            }
            Some(CutBar::Misfit) => ("Saved cuts don't fit this side", String::new(), None),
            Some(CutBar::Unreadable) => ("Can't read saved cuts", String::new(), None),
        };
        let actions: Vec<(&str, &str)> = action.iter().map(|a| (a.0, a.1)).collect();
        // Nothing changes a side while another one is opening.
        let opening = self.loading.is_some();
        let (mut dismissed, mut clicked) = (false, None);
        egui::Panel::top("cuts")
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                if opening {
                    ui.disable();
                }
                (dismissed, clicked) = w::notice_bar(ui, what, &detail, &actions);
            });
        let asked = if dismissed { Some(BarAction::Close) } else { clicked.and(action).map(|a| a.2) };
        let Some(asked) = asked else { return };
        // A field being typed in applies first, to the cuts it was typed for.
        if !self.wait_for_field(ui.ctx(), Pending::Bar(asked)) {
            self.bar_action(ui.ctx(), asked);
        }
    }

    pub(super) fn bar_action(&mut self, ctx: &egui::Context, asked: BarAction) {
        match asked {
            BarAction::Close => self.cut_bar = None,
            BarAction::FindAgain => self.find_cuts_again(),
            BarAction::UseSaved => {
                if let Some(CutBar::Swap(c)) = &self.cut_bar {
                    self.use_saved_cuts(c.clone());
                }
            }
        }
        ctx.request_repaint();
    }

    /// For the check screenshot: the cuts of the demo side as if its files held them.
    pub(super) fn show_demo_saved_cuts(&mut self) {
        let year = Local::now().year();
        let modified = Local.with_ymd_and_hms(year, 12, 24, 12, 0, 0).single().map(SystemTime::from);
        let c = SavedCuts { regions: self.slices(), album: None, titles: Vec::new(), from_markers: true, modified };
        self.place_saved(&c);
        self.history.reset(self.doc());
        self.cut_bar = Some(CutBar::Swap(c));
    }
}
