//! The File info panel: facts about the side, nothing to set.

use eframe::egui::Ui;

use super::SlicerApp;
use super::frame::format_text;
use crate::export;
use crate::ui::widgets as w;

/// A level in dB with a real minus sign.
fn db(level: f32) -> String {
    format!("{level:.0} dB").replace('-', "\u{2212}")
}

impl SlicerApp {
    pub(super) fn info_panel(&mut self, ui: &mut Ui) {
        let Some(a) = self.audio.clone() else { return };
        w::section(ui, true, None, |ui| {
            // Also here, because the top bar may have too little room for it.
            w::value_row_full(ui, "Side", &a.name, &a.name);
            w::value_row(ui, "Format", &format_text(a.rate, a.bits, a.channels), "");
            // The folder's own name; where it is stands in the tooltip.
            let folder = a.path.as_deref().and_then(|p| p.parent()).filter(|d| !d.as_os_str().is_empty());
            let name = folder.map(|d| d.file_name().unwrap_or(d.as_os_str()).to_string_lossy().into_owned());
            let full = folder.map(|d| d.display().to_string()).unwrap_or_default();
            w::value_row_full(ui, "Folder", name.as_deref().unwrap_or("None"), &full);
            let (from, file) = self.titles_from();
            w::value_row_full(ui, "Titles from", from, &file);
        });
        w::section(ui, false, Some("Levels"), |ui| {
            let Some(an) = &self.analysis else { return };
            w::value_row(ui, "Groove noise", &db(an.floor_db), "Level of the empty groove");
            w::value_row(ui, "Music", &db(an.music_db), "Typical level of the music");
            w::value_row(ui, "Threshold", &db(self.threshold_db), "What is quieter counts as a pause");
        });
    }

    /// Where the titles of the table are from, and the file if it is one.
    pub(super) fn titles_from(&self) -> (&'static str, String) {
        let number = |i: usize| format!("Track {:02}", i + 1);
        let release = self.release_titles();
        // Every title is as the source has it, then as `rest` has it, or else still its
        // number: the source may list fewer tracks than there are.
        let from = |source: &[String], rest: &[String]| {
            !source.is_empty()
                && self.titles.iter().enumerate().all(|(i, t)| match source.get(i).filter(|name| !self.names_nothing(i, name)).or(rest.get(i)) {
                    Some(name) => t == name,
                    None => *t == number(i),
                })
        };
        if from(&release, &[]) {
            ("Discogs", String::new())
        } else if from(&self.names_read, &release) {
            let path = self.audio.as_ref().and_then(|a| a.path.as_deref()).map(export::sidecars).map(|s| s.names);
            let name = path.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
            ("Names file", name.unwrap_or_default())
        } else if self.titles.iter().enumerate().all(|(i, t)| *t == number(i)) {
            ("Not named", String::new())
        } else {
            ("Typed by hand", String::new())
        }
    }
}
