//! Reads the cut lists beside a side and judges them.

use std::path::Path;
use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local};

use crate::app::MIN_TRACK_S;
use crate::export::{self, CueCuts};

/// An end this far after the side still fits, in seconds.
const AFTER_END_S: f64 = 0.05;
/// Tracks can overlap this much, in seconds.
const OVERLAP_S: f64 = 0.02;
/// Cuts this close are the same cuts, in seconds.
const SAME_S: f64 = 0.02;
/// Allows for the rounding of a time that is exactly at a limit.
const ROUNDING_S: f64 = 1e-6;

/// The cuts that the lists beside a side hold.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedCuts {
    pub regions: Vec<(f64, f64)>,
    /// From the CUE sheet, also when the cuts come from the marker list.
    pub album: Option<String>,
    /// From the CUE sheet if it has as many tracks as `regions`, else empty.
    pub titles: Vec<String>,
    /// Of the file the cuts come from.
    pub modified: Option<SystemTime>,
}

/// What `read` found.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    /// There is no list.
    None,
    Cuts(SavedCuts),
    /// No list that can be read fits the side.
    Misfit,
    /// No list can be read.
    Unreadable,
}

/// The text of a list. `None`: there is no file. An error: the file cannot be opened.
fn list_text(path: &Path) -> Option<std::io::Result<String>> {
    match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        read => Some(read.map(|bytes| String::from_utf8_lossy(&bytes).into_owned())),
    }
}

/// Gives each track of a CUE sheet an end.
fn with_ends(regions: &[(f64, Option<f64>)], duration: f64, side_end: f64) -> Vec<(f64, f64)> {
    let ends = |(i, &(start, end)): (usize, &(f64, Option<f64>))| {
        let end = end.or_else(|| regions.get(i + 1).map(|next| next.0));
        (start, end.unwrap_or(if side_end > start { side_end } else { duration }))
    };
    regions.iter().enumerate().map(ends).collect()
}

/// The regions, cut at the end of the side, if they fit it.
fn fitting(regions: &[(f64, f64)], duration: f64) -> Option<Vec<(f64, f64)>> {
    if regions.is_empty() || regions.iter().any(|&(start, end)| start < 0.0 || end > duration + AFTER_END_S) {
        return None;
    }
    let cut: Vec<(f64, f64)> = regions.iter().map(|&(start, end)| (start, end.min(duration))).collect();
    let short = cut.iter().any(|r| r.1 - r.0 < MIN_TRACK_S - ROUNDING_S);
    let overlap = cut.windows(2).any(|w| w[0].1 - w[1].0 > OVERLAP_S + ROUNDING_S);
    (!short && !overlap).then_some(cut)
}

/// Reads the marker list and the CUE sheet beside `side`. The marker list counts first.
/// `side_end`: the detected end of the music, for the last track of a CUE sheet.
pub fn read(side: &Path, duration: f64, side_end: f64) -> Found {
    let paths = export::sidecars(side);
    // For each list: `None` when it is not there, `Some(None)` when it cannot be read.
    // A text file without the first line of a marker list is not a list.
    let markers = list_text(&paths.markers)
        .filter(|text| text.as_ref().map_or(true, |t| t.trim_start_matches('\u{feff}').starts_with("Marker file version")))
        .map(|text| text.ok().and_then(|t| export::parse_rx_markers(&t).ok()));
    let cue: Option<Option<CueCuts>> = list_text(&paths.cue).map(|text| text.ok().and_then(|t| export::parse_cue(&t).ok()));
    let sheet = cue.as_ref().and_then(Option::as_ref);

    let from_markers = || {
        let regions = markers.as_ref()?.as_ref()?;
        Some((fitting(regions, duration)?, &paths.markers))
    };
    let from_cue = || Some((fitting(&with_ends(&sheet?.regions, duration, side_end), duration)?, &paths.cue));
    let Some((regions, source)) = from_markers().or_else(from_cue) else {
        let lists = [markers.map(|m| m.is_some()), cue.map(|c| c.is_some())];
        return if lists.contains(&Some(true)) {
            Found::Misfit
        } else if lists.contains(&Some(false)) {
            Found::Unreadable
        } else {
            Found::None
        };
    };
    Found::Cuts(SavedCuts {
        album: sheet.map(|s| s.album.clone()).filter(|a| !a.is_empty()),
        titles: sheet.filter(|s| s.titles.len() == regions.len()).map(|s| s.titles.clone()).unwrap_or_default(),
        modified: std::fs::metadata(source).and_then(|m| m.modified()).ok(),
        regions,
    })
}

/// Whether both have the same tracks.
pub fn same_cuts(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() <= SAME_S + ROUNDING_S;
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1))
}

/// "5 tracks, Dec 24"; "1 track, Dec 24, 2025" in another year; no date when unknown.
pub fn summary(c: &SavedCuts, now: DateTime<Local>) -> String {
    let n = c.regions.len();
    let tracks = format!("{n} track{}", if n == 1 { "" } else { "s" });
    let Some(modified) = c.modified else { return tracks };
    let modified = DateTime::<Local>::from(modified);
    let date = if modified.year() == now.year() { "%b %-d" } else { "%b %-d, %Y" };
    format!("{tracks}, {}", modified.format(date))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use chrono::{Local, TimeZone};

    use super::*;
    use crate::export::{write_sidecars, SidecarChoice, Slice};

    const MARKERS: SidecarChoice = SidecarChoice { cue: false, llc: false, markers: true };
    const CUE: SidecarChoice = SidecarChoice { cue: true, llc: false, markers: false };
    const BOTH: SidecarChoice = SidecarChoice { cue: true, llc: false, markers: true };

    const GOOD: [(f64, f64); 2] = [(5.0, 30.0), (32.0, 60.0)];

    /// A new empty folder for one test, and the side in it. The side needs no audio.
    fn side(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vinyl-slicer-saved-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("Side.wav")
    }

    fn write(side: &Path, regions: &[(f64, f64)], titles: &str, choice: SidecarChoice) {
        let slices: Vec<Slice> = regions
            .iter()
            .enumerate()
            .map(|(i, &(start, end))| Slice { start, end, title: format!("{titles} {}", i + 1) })
            .collect();
        write_sidecars(side, "The Testers - Demo", &slices, choice).unwrap();
    }

    /// Reads with the duration 100 and the end of the music at 95.
    fn found(side: &Path) -> Found {
        read(side, 100.0, 95.0)
    }

    fn cuts(side: &Path) -> SavedCuts {
        match found(side) {
            Found::Cuts(c) => c,
            other => panic!("{other:?}"),
        }
    }

    fn assert_regions(c: &SavedCuts, want: &[(f64, f64)]) {
        assert_eq!(c.regions.len(), want.len(), "{:?}", c.regions);
        for (got, want) in c.regions.iter().zip(want) {
            assert!((got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-6, "{:?}", c.regions);
        }
    }

    fn done(side: &Path) {
        std::fs::remove_dir_all(side.parent().unwrap()).unwrap();
    }

    fn damaged_markers(side: &Path) {
        std::fs::write(side.with_extension("txt"), "Marker file version: 1\nTime format: Time\nRegion 1\tsoon\t\t\n").unwrap();
    }

    #[test]
    fn without_lists_there_is_nothing() {
        let side = side("nothing");
        assert_eq!(found(&side), Found::None);
        done(&side);
    }

    #[test]
    fn the_marker_list_gives_the_cuts() {
        let side = side("markers");
        write(&side, &GOOD, "T", BOTH);
        let c = cuts(&side);
        assert_regions(&c, &GOOD);
        assert_eq!(c.album.as_deref(), Some("The Testers - Demo"));
        let written = std::fs::metadata(side.with_extension("txt")).unwrap().modified().unwrap();
        assert_eq!(c.modified, Some(written));
        done(&side);
    }

    #[test]
    fn a_cue_sheet_alone_ends_with_the_music() {
        let side = side("cue-alone");
        write(&side, &GOOD, "T", CUE);
        let c = cuts(&side);
        assert_regions(&c, &[(5.0, 30.0), (32.0, 95.0)]);
        assert_eq!(c.titles, ["T 1", "T 2"]);
        // A music end before the last start cannot end the track.
        let Found::Cuts(c) = read(&side, 100.0, 20.0) else { panic!() };
        assert_regions(&c, &[(5.0, 30.0), (32.0, 100.0)]);
        done(&side);
    }

    #[test]
    fn a_cue_sheet_never_competes_with_the_markers() {
        let side = side("no-contest");
        write(&side, &GOOD, "T", MARKERS);
        write(&side, &[(1.0, 20.0), (21.0, 40.0), (41.0, 60.0)], "Cue", CUE);
        let c = cuts(&side);
        assert_regions(&c, &GOOD);
        assert_eq!(c.titles, Vec::<String>::new());
        assert_eq!(c.album.as_deref(), Some("The Testers - Demo"));
        done(&side);
    }

    #[test]
    fn a_cue_sheet_gives_the_titles() {
        let side = side("titles");
        write(&side, &GOOD, "T", MARKERS);
        write(&side, &[(1.0, 20.0), (21.0, 40.0)], "Cue", CUE);
        let c = cuts(&side);
        assert_regions(&c, &GOOD);
        assert_eq!(c.titles, ["Cue 1", "Cue 2"]);
        done(&side);
    }

    #[test]
    fn a_cue_sheet_stands_in_for_markers_that_do_not_fit() {
        let side = side("stand-in");
        write(&side, &[(5.0, 130.0)], "T", MARKERS);
        write(&side, &GOOD, "T", CUE);
        assert_regions(&cuts(&side), &[(5.0, 30.0), (32.0, 95.0)]);
        done(&side);
    }

    #[test]
    fn a_cue_sheet_without_pauses_has_none() {
        let side = side("no-pauses");
        write(&side, &[(0.0, 30.0), (30.0, 60.0), (60.0, 90.0)], "T", CUE);
        let text = std::fs::read_to_string(side.with_extension("cue")).unwrap();
        let text: String = text.lines().filter(|l| !l.contains("INDEX 00")).map(|l| format!("{l}\n")).collect();
        std::fs::write(side.with_extension("cue"), text).unwrap();
        assert_regions(&cuts(&side), &[(0.0, 30.0), (30.0, 60.0), (60.0, 95.0)]);
        done(&side);
    }

    #[test]
    fn notes_beside_the_side_are_no_list() {
        let side = side("notes");
        std::fs::write(side.with_extension("txt"), "bought in Leipzig").unwrap();
        assert_eq!(found(&side), Found::None);
        done(&side);
    }

    #[test]
    fn a_damaged_marker_list_is_unreadable() {
        let side = side("damaged");
        damaged_markers(&side);
        assert_eq!(found(&side), Found::Unreadable);
        done(&side);
    }

    #[test]
    fn a_list_that_cannot_be_opened_is_unreadable() {
        for ext in ["txt", "cue"] {
            let side = side(&format!("closed-{ext}"));
            std::fs::create_dir(side.with_extension(ext)).unwrap();
            assert_eq!(found(&side), Found::Unreadable, "{ext}");
            done(&side);
        }
    }

    #[test]
    fn an_unreadable_marker_list_gives_way_to_the_cue_sheet() {
        let side = side("give-way");
        write(&side, &GOOD, "T", CUE);
        damaged_markers(&side);
        assert_regions(&cuts(&side), &[(5.0, 30.0), (32.0, 95.0)]);
        done(&side);
    }

    #[test]
    fn a_list_that_was_read_says_more_than_one_that_was_not() {
        let side = side("mixed");
        damaged_markers(&side);
        write(&side, &[(5.0, 30.0), (130.0, 140.0)], "T", CUE);
        assert_eq!(found(&side), Found::Misfit);
        done(&side);
    }

    #[test]
    fn a_losslesscut_project_alone_is_not_read() {
        let side = side("llc");
        write(&side, &GOOD, "T", SidecarChoice { cue: false, llc: true, markers: false });
        assert_eq!(found(&side), Found::None);
        done(&side);
    }

    #[test]
    fn cuts_after_the_end_do_not_fit() {
        let side = side("after-end");
        write(&side, &[(5.0, 130.0)], "T", MARKERS);
        assert_eq!(found(&side), Found::Misfit);
        done(&side);
    }

    #[test]
    fn an_end_just_after_the_side_is_cut_to_it() {
        let side = side("just-after");
        write(&side, &[(5.0, 100.04)], "T", MARKERS);
        assert_eq!(cuts(&side).regions, [(5.0, 100.0)]);
        write(&side, &[(5.0, 100.06)], "T", MARKERS);
        assert_eq!(found(&side), Found::Misfit);
        done(&side);
    }

    #[test]
    fn a_list_without_tracks_does_not_fit() {
        let side = side("no-tracks");
        write(&side, &[], "T", MARKERS);
        assert_eq!(found(&side), Found::Misfit);
        std::fs::remove_file(side.with_extension("txt")).unwrap();
        write(&side, &[], "T", CUE);
        assert_eq!(found(&side), Found::Misfit);
        done(&side);
    }

    #[test]
    fn overlapping_empty_and_tiny_tracks_do_not_fit() {
        let side = side("overlap");
        for regions in [&[(0.0, 50.0), (40.0, 90.0)][..], &[(10.0, 10.0)], &[(10.0, 10.1)]] {
            write(&side, regions, "T", MARKERS);
            assert_eq!(found(&side), Found::Misfit, "{regions:?}");
        }
        // The limits themselves still fit.
        for regions in [&[(0.0, 50.0), (49.99, 90.0)][..], &[(10.0, 10.2)]] {
            write(&side, regions, "T", MARKERS);
            assert_regions(&cuts(&side), regions);
        }
        done(&side);
    }

    #[test]
    fn a_cue_sheet_for_two_files_does_not_fit() {
        let side = side("two-files");
        let text = "FILE \"a.wav\" WAVE\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00\nFILE \"b.wav\" WAVE\n  TRACK 02 AUDIO\n    INDEX 01 00:10:00\n";
        std::fs::write(side.with_extension("cue"), text).unwrap();
        assert_eq!(found(&side), Found::Misfit);
        done(&side);
    }

    #[test]
    fn old_letters_in_a_cue_sheet_do_not_matter() {
        let side = side("old-letters");
        let text = b"FILE \"a.wav\" WAVE\r\n  TRACK 01 AUDIO\r\n    TITLE \"Gr\xFC\x6E\"\r\n    INDEX 01 00:00:00\r\n";
        std::fs::write(side.with_extension("cue"), text).unwrap();
        let c = cuts(&side);
        assert_eq!(c.titles, ["Gr\u{fffd}n"]);
        assert_eq!(c.album, None);
        done(&side);
    }

    #[test]
    fn cuts_are_the_same_within_two_hundredths() {
        assert!(same_cuts(&GOOD, &[(5.02, 30.0), (32.0, 59.98)]));
        assert!(!same_cuts(&GOOD, &[(5.03, 30.0), (32.0, 60.0)]));
        assert!(!same_cuts(&GOOD, &[(5.0, 30.0), (32.0, 60.03)]));
        assert!(!same_cuts(&GOOD, &GOOD[..1]));
    }

    #[test]
    fn the_summary_names_the_year_only_when_it_is_another() {
        let day = |year| Local.with_ymd_and_hms(year, 12, 24, 12, 0, 0).unwrap();
        let saved = |tracks: usize, modified: Option<chrono::DateTime<Local>>| SavedCuts {
            regions: vec![(0.0, 1.0); tracks],
            album: None,
            titles: Vec::new(),
            modified: modified.map(Into::into),
        };
        assert_eq!(summary(&saved(5, Some(day(2026))), day(2026)), "5 tracks, Dec 24");
        assert_eq!(summary(&saved(1, Some(day(2025))), day(2026)), "1 track, Dec 24, 2025");
        assert_eq!(summary(&saved(2, None), day(2026)), "2 tracks");
    }
}
