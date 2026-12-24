//! The dialog on top of the window: Export and Settings, and the two questions, before
//! replacing files and before unsaved changes are left behind.

use eframe::egui;

use super::save::{Leave, Then};
use super::SlicerApp;
use crate::ui::widgets::{self as w, Kind};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Dialog {
    Export,
    Settings,
    /// These files exist and may hold something of the person's.
    Replace { files: Vec<String>, then: Then },
    /// The side has unsaved changes.
    Unsaved(Leave),
}

/// The answer to a question of two or three buttons.
#[derive(Clone, Copy)]
enum Answer {
    Yes,
    DontSave,
    Cancel,
}

impl SlicerApp {
    pub(super) fn dialog_window(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.clone() else { return };
        let closed = match &dialog {
            Dialog::Export => w::dialog(ctx, "Export", |ui| self.save_section(ui)),
            Dialog::Settings => w::dialog(ctx, "Settings", |ui| {
                self.token_ui(ui);
                w::section(ui, false, Some("Updates"), |ui| self.updates_section(ui));
            }),
            Dialog::Replace { files, then } => {
                self.replace_dialog(ctx, files, then);
                false
            }
            Dialog::Unsaved(to) => {
                self.unsaved_dialog(ctx, to);
                false
            }
        };
        // Not when what it holds has opened another dialog.
        if closed && self.dialog.as_ref() == Some(&dialog) {
            self.dialog = None;
        }
    }

    fn replace_dialog(&mut self, ctx: &egui::Context, files: &[String], then: &Then) {
        let s = if files.len() == 1 { "" } else { "s" };
        let title = format!("Replace {} file{s}?", files.len());
        let (answer, left) = w::modal(
            ctx,
            &title,
            |ui| files.iter().for_each(|f| w::line(ui, f, false)),
            |ui| {
                let yes = w::button(ui, Kind::Primary, "Replace", "", None).clicked();
                let no = w::button(ui, Kind::Secondary, "Cancel", "", None).clicked();
                if yes { Some(Answer::Yes) } else { no.then_some(Answer::Cancel) }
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
                self.start_export(files);
            }
        }
    }

    fn unsaved_dialog(&mut self, ctx: &egui::Context, to: &Leave) {
        let why = self.no_kind();
        let (answer, left) = w::modal(
            ctx,
            "Save changes to this side?",
            |_| {},
            |ui| {
                let save = w::button(ui, Kind::Primary, "Save", "", why).clicked();
                let drop = w::button(ui, Kind::Secondary, "Don't save", "", None).clicked();
                let cancel = w::button(ui, Kind::Secondary, "Cancel", "", None).clicked();
                [(save, Answer::Yes), (drop, Answer::DontSave), (cancel, Answer::Cancel)].into_iter().find_map(|(on, a)| on.then_some(a))
            },
        );
        match answer.or(left.then_some(Answer::Cancel)) {
            Some(Answer::Yes) => self.save(ctx, Some(to.clone())),
            Some(Answer::DontSave) => self.go(ctx, to.clone()),
            Some(Answer::Cancel) => self.stay(),
            None => {}
        }
    }
}
