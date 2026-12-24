//! The Titles panel: artist and album, names from the file beside the side, the release
//! from Discogs and the tags it does not have. Loading a release and what it does to the
//! titles are in `crate::app`; the lookup and the tags are in `crate::discogs`.

use eframe::egui::{self, Ui};

use super::SlicerApp;
use super::frame::Tool;
use crate::discogs;
use crate::export;
use crate::ui::icons;
use crate::ui::widgets::{self as w, Kind};

/// The fold "Your own tags" among the window settings.
pub(super) const OWN_TAGS: &str = "own-tags";

/// The longest tooltip, in characters.
const TIP: usize = 60;
/// The end of a names file, which a shortened name keeps.
const NAMES_END: &str = "-tracks.txt";

/// `before`, the name of the file and `after`, as one tooltip: a long name is cut in
/// the middle.
fn about_file(before: &str, name: &str, after: &str) -> String {
    let room = TIP - before.chars().count() - after.chars().count();
    let n = name.chars().count();
    if n <= room {
        return format!("{before}{name}{after}");
    }
    let end = NAMES_END.chars().count();
    let head: String = name.chars().take(room - end - 1).collect();
    let tail: String = name.chars().skip(n - end).collect();
    format!("{before}{head}…{tail}{after}")
}

impl SlicerApp {
    /// The icons of the panel's header.
    pub(super) fn titles_icons(&mut self, ui: &mut Ui) {
        let none = self.discogs.is_none() && self.discogs_job.is_none();
        let why = none.then_some("Load a release first");
        if w::icon_button(ui, icons::TRASH, "Remove release", "Remove release; the titles stay", why).clicked() {
            self.remove_release();
        }
    }

    pub(super) fn titles_panel(&mut self, ui: &mut Ui) {
        self.panel_with_action(ui, Tool::Titles, Self::title_sections, Self::titles_action);
    }

    fn title_sections(&mut self, ui: &mut Ui) -> bool {
        w::section(ui, true, None, |ui| {
            // Typed here, it is one step when the field is left.
            if w::text_row(ui, "Artist - Album", "Written into cut lists as artist and album", "", &mut self.album, None).lost_focus() {
                self.record("Artist - Album changed");
            }
            self.read_from_file(ui);
        });
        w::section(ui, false, Some("Discogs"), |ui| {
            let field = w::text_row(ui, "Release link", "", "link or number", &mut self.discogs_ref, None);
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.start_discogs();
            }
            if self.discogs.is_none() && self.discogs_job.is_none() && self.discogs_ref.trim().is_empty() {
                w::note(ui, "Copy the link of your record's page on Discogs.");
            }
            self.loaded_release(ui);
        });
        w::section(ui, false, None, |ui| self.own_tags(ui));
        true
    }

    fn read_from_file(&mut self, ui: &mut Ui) {
        let path = self.audio.as_ref().and_then(|a| a.path.as_deref()).map(export::sidecars).map(|s| s.names);
        let (tip, why) = match &path {
            None => (String::new(), Some("The demo recording has no file".to_string())),
            Some(p) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if self.names_file_there {
                    (about_file("Read ", &name, ""), None)
                } else {
                    (String::new(), Some(about_file("No ", &name, " beside the recording")))
                }
            }
        };
        if w::button(ui, Kind::Secondary, "Read from file", &tip, why.as_deref()).clicked() {
            self.load_names_from_side();
        }
    }

    /// The release, the side of it in this file, and what does not fit.
    fn loaded_release(&mut self, ui: &mut Ui) {
        let Some(d) = &self.discogs else { return };
        w::line(ui, &d.name, false);
        if !d.details.is_empty() {
            w::line(ui, &d.details, true);
        }
        if d.side.is_none() {
            w::problem(ui, "Release not used yet", "Choose the sides in this file.");
        }
        if let Some(side) = side_choice(ui, d) {
            self.choose_release_side(side);
        }
        let found = self.titles.len();
        let Some(n) = self.discogs_side_count().filter(|n| *n != found) else { return };
        let s = if n == 1 { "" } else { "s" };
        w::problem(ui, &format!("Release lists {n} track{s}, found {found}"), "");
        // As "Split again": it replaces hand-set cuts, and says so first.
        if self.from_saved {
            w::note(ui, "Replaces your saved cuts.");
        } else if self.edited {
            w::note(ui, "Replaces your hand-set cuts.");
        }
        let split = !self.edited && self.settings == self.applied && self.applied.track_count as usize == n;
        let why = split.then_some("Not enough pauses found");
        if w::button(ui, Kind::Secondary, &format!("Split into {n}"), "Find the pauses for this many tracks", why).clicked() {
            self.split_into(n);
        }
    }

    fn own_tags(&mut self, ui: &mut Ui) {
        let was = self.open_folds.contains(OWN_TAGS);
        let mut open = was;
        // Without these they would be written nowhere.
        let why = match &self.discogs {
            None => Some("Load a release first"),
            Some(d) if d.side.is_none() => Some("Choose the sides in this file first"),
            Some(_) => (!self.discogs_tag).then_some("Turn on Discogs tags in Export"),
        };
        let tags = &mut self.tag_opts;
        w::fold(ui, &mut open, "Your own tags", |ui| {
            ui.add_enabled_ui(why.is_none(), |ui| {
                w::text_row(ui, "Encoded by", "Written into the track files as ENCODED BY", "", &mut tags.encoded_by, why);
                w::text_row(ui, "Rating", "Written into the track files as RATING", "", &mut tags.rating, why);
            });
        });
        if open != was {
            if open {
                self.open_folds.insert(OWN_TAGS.into());
            } else {
                self.open_folds.remove(OWN_TAGS);
            }
            self.save_window();
        }
    }

    fn titles_action(&mut self, ui: &mut Ui) {
        if self.discogs_job.is_some() {
            if w::progress(ui, None, "Loading release") {
                // The request runs to its end unseen; its answer is dropped.
                self.discogs_job = None;
            }
            return;
        }
        let why = self.discogs_ref.trim().is_empty().then_some("Enter a release link first");
        if w::button_wide(ui, Kind::Primary, "Load release", "Titles and tags from Discogs", why).clicked() {
            self.start_discogs();
        }
    }
}

/// Which sides of the release the file holds: one, the two of a record, or all. Returns a new choice.
fn side_choice(ui: &mut Ui, d: &super::DiscogsState) -> Option<String> {
    let unlettered = d.sides.len() <= 1 && d.sides.first().is_none_or(|s| s.0.is_empty());
    // A release without sides has nothing to choose, once it is used.
    if unlettered && d.side.is_some() {
        return None;
    }
    let name = |k: &str| match k {
        "" if unlettered => "All".to_string(),
        "" => "–".to_string(),
        k => k.to_string(),
    };
    let mut choices: Vec<(String, String, usize)> = d.sides.iter().map(|(k, v)| (k.clone(), name(k), v.len())).collect();
    // The two sides of a record, and what the file name says if that is something else.
    let mut together = discogs::side_pairs(&d.sides);
    together.extend(d.side.iter().filter(|s| s.contains('+') && !together.contains(s)).cloned().collect::<Vec<_>>());
    for side in together {
        let count = discogs::side_tracks(&d.sides, &side).map_or(0, |t| t.len());
        choices.push((side.clone(), side, count));
    }
    if d.sides.len() > 1 {
        choices.push((discogs::ALL_SIDES.into(), "All".into(), d.sides.iter().map(|(_, v)| v.len()).sum()));
    }
    let tracks = |n: usize| format!("{n} track{}", if n == 1 { "" } else { "s" });
    let mut side = d.side.clone();
    if choices.len() <= 4 {
        let tips: Vec<String> = choices.iter().map(|c| tracks(c.2)).collect();
        let options: Vec<(Option<String>, &str, &str)> =
            choices.iter().zip(&tips).map(|((k, n, _), tip)| (Some(k.clone()), n.as_str(), tip.as_str())).collect();
        w::segmented(ui, "Sides in file", &mut side, &options);
    } else {
        let names: Vec<String> = choices.iter().map(|(_, n, count)| format!("{n}, {}", tracks(*count))).collect();
        let chosen = choices.iter().position(|c| Some(&c.0) == side.as_ref());
        if let Some(i) = w::drop_down(ui, "Sides in file", chosen, &names) {
            side = Some(choices[i].0.clone());
        }
    }
    side.filter(|s| d.side.as_ref() != Some(s))
}

/// A made-up release with these many tracks on side A, B and so on, for `--screenshot`
/// and tests.
pub(super) fn demo_release(sides: &[usize]) -> discogs::Release {
    const TITLES: [&str; 12] = [
        "Lantern Quay", "Slow Tide", "Copper Morning", "The Ferry Clock", "Salt and Cedar", "Night Signals",
        "Paper Harbour", "Low Water", "Gull Street", "Amber Room", "Northern Pier", "Last Boat Home",
    ];
    let tracklist: Vec<serde_json::Value> = sides
        .iter()
        .zip('A'..)
        .flat_map(|(&n, side)| (1..=n).map(move |i| (side, i)))
        .enumerate()
        .map(|(k, (side, i))| serde_json::json!({ "position": format!("{side}{i}"), "type_": "track", "title": TITLES[k % TITLES.len()] }))
        .collect();
    let json = serde_json::json!({
        "id": 1234567,
        "title": "Harbour Lights",
        "year": 1974,
        "artists": [{ "name": "Nora Vale Quartet" }],
        "labels": [{ "name": "Example Sound", "catno": "EXS 001" }],
        "tracklist": tracklist,
    });
    discogs::Release { json, artists: Default::default() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_long_names_file_keeps_its_end_in_the_tooltip() {
        let name = format!("{}-tracks.txt", "a".repeat(120));
        let tip = super::about_file("No ", &name, " beside the recording");
        assert_eq!(tip.chars().count(), 60);
        assert!(tip.starts_with("No aaa") && tip.ends_with("…-tracks.txt beside the recording"), "{tip}");
        assert_eq!(super::about_file("Read ", "B-tracks.txt", ""), "Read B-tracks.txt");
    }
}
