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
    /// From the CUE sheet if it has as many tracks as `regions` and at least one title.
    /// Else empty.
    pub titles: Vec<String>,
    /// The cuts come from the marker list, else from the CUE sheet.
    pub from_markers: bool,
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
        read => Some(read.map(|bytes| decode(&bytes))),
    }
}

/// The Windows-1252 letters for the bytes 0x80 to 0x9F.
/// Five bytes have no letter, so they keep their C1 characters.
const WINDOWS_1252: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

/// The text of a list file:
/// - UTF-16 when the file starts with a UTF-16 byte order mark
/// - else UTF-8 when all bytes are valid UTF-8
/// - else Windows-1252
fn decode(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.chunks_exact(2).map(|pair| unit([pair[0], pair[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    let letter = |&byte: &u8| match byte {
        0x80..=0x9f => WINDOWS_1252[usize::from(byte - 0x80)],
        _ => char::from(byte),
    };
    match bytes {
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => {
            let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
            std::str::from_utf8(bytes).map_or_else(|_| bytes.iter().map(letter).collect(), str::to_string)
        }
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

/// A text file without this first line is not a marker list.
fn is_marker_list(text: &str) -> bool {
    text.trim_start_matches('\u{feff}').starts_with("Marker file version")
}

/// Whether there is a marker list beside `side`, good or damaged.
/// A file that cannot be opened counts as one.
pub fn has_marker_list(side: &Path) -> bool {
    list_text(&export::sidecars(side).markers).is_some_and(|text| text.map_or(true, |t| is_marker_list(&t)))
}

/// Why the marker list beside `side` cannot be read.
/// `None`: the list is good, there is no file, or the text is no marker list.
pub fn marker_error(side: &Path) -> Option<String> {
    match list_text(&export::sidecars(side).markers)? {
        Err(e) => Some(e.to_string()),
        Ok(text) => export::parse_rx_markers(&text).err().filter(|_| is_marker_list(&text)),
    }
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
    let markers = list_text(&paths.markers)
        .filter(|text| text.as_ref().map_or(true, |t| is_marker_list(t)))
        .map(|text| text.ok().and_then(|t| export::parse_rx_markers(&t).ok()));
    let cue: Option<Option<CueCuts>> = list_text(&paths.cue).map(|text| text.ok().and_then(|t| export::parse_cue(&t).ok()));
    let sheet = cue.as_ref().and_then(Option::as_ref);

    let marker_cuts = || {
        // A marker without a length is not a track.
        let regions: Vec<(f64, f64)> = markers.as_ref()?.as_ref()?.iter().copied().filter(|r| r.0 != r.1).collect();
        Some((fitting(&regions, duration)?, &paths.markers))
    };
    let from_cue = || Some((fitting(&with_ends(&sheet?.regions, duration, side_end), duration)?, &paths.cue));
    let Some((regions, source)) = marker_cuts().or_else(from_cue) else {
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
        titles: sheet
            .filter(|s| s.titles.len() == regions.len() && s.titles.iter().any(|t| !t.is_empty()))
            .map(|s| s.titles.clone())
            .unwrap_or_default(),
        from_markers: source == &paths.markers,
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
    fn only_a_damaged_marker_list_has_an_error() {
        let side = side("error");
        assert_eq!(marker_error(&side), None);
        std::fs::write(side.with_extension("txt"), "bought in Leipzig").unwrap();
        assert_eq!(marker_error(&side), None);
        // Notes in another encoding are no list either.
        std::fs::write(side.with_extension("txt"), b"gekauft in K\xF6ln").unwrap();
        assert_eq!(marker_error(&side), None);
        write(&side, &GOOD, "T", MARKERS);
        assert_eq!(marker_error(&side), None);
        damaged_markers(&side);
        let error = marker_error(&side).unwrap();
        assert!(error.starts_with("Can't read the time: Region 1"), "{error}");
        std::fs::remove_file(side.with_extension("txt")).unwrap();
        std::fs::create_dir(side.with_extension("txt")).unwrap();
        assert!(marker_error(&side).is_some());
        done(&side);
    }

    #[test]
    fn one_damaged_end_makes_the_marker_list_unreadable() {
        let side = side("damaged-end");
        write(&side, &GOOD, "T", MARKERS);
        let list = side.with_extension("txt");
        let text = std::fs::read_to_string(&list).unwrap();
        let damaged = text.replace("00:01:00,00000000", "soon");
        assert_ne!(damaged, text);
        std::fs::write(&list, damaged).unwrap();
        assert_eq!(found(&side), Found::Unreadable);
        write(&side, &[(6.0, 31.0), (33.0, 61.0)], "T", CUE);
        assert_regions(&cuts(&side), &[(6.0, 31.0), (33.0, 95.0)]);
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

    /// A CUE sheet with one track. It has the given performer, album and track title.
    fn one_track(performer: &[u8], album: &[u8], title: &[u8]) -> Vec<u8> {
        [
            &b"PERFORMER \""[..],
            performer,
            b"\"\r\nTITLE \"",
            album,
            b"\"\r\nFILE \"a.wav\" WAVE\r\n  TRACK 01 AUDIO\r\n    TITLE \"",
            title,
            b"\"\r\n    INDEX 01 00:00:00\r\n",
        ]
        .concat()
    }

    fn utf16(text: &str, bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
        std::iter::once(0xfeff).chain(text.encode_utf16()).flat_map(bytes).collect()
    }

    #[test]
    fn a_windows_1252_cue_sheet_keeps_its_letters() {
        let side = side("ansi");
        let text = one_track(b"J\xFCrgen", b"Gr\xFCn", b"Gr\xFCn isn\x92t \x80 \x93a\x94 \x96 \x9F\x81");
        std::fs::write(side.with_extension("cue"), text).unwrap();
        let c = cuts(&side);
        assert_eq!(c.album.as_deref(), Some("J\u{fc}rgen - Gr\u{fc}n"));
        assert_eq!(c.titles, ["Gr\u{fc}n isn\u{2019}t \u{20ac} \u{201c}a\u{201d} \u{2013} \u{178}\u{81}"]);
        done(&side);
    }

    #[test]
    fn a_utf8_cue_sheet_keeps_its_letters_with_and_without_a_mark() {
        let side = side("utf8");
        for mark in ["", "\u{feff}"] {
            let text = one_track("J\u{fc}rgen".as_bytes(), b"A", "Gr\u{fc}n".as_bytes());
            std::fs::write(side.with_extension("cue"), [mark.as_bytes(), text.as_slice()].concat()).unwrap();
            let c = cuts(&side);
            assert_eq!(c.album.as_deref(), Some("J\u{fc}rgen - A"), "{mark:?}");
            assert_eq!(c.titles, ["Gr\u{fc}n"]);
        }
        done(&side);
    }

    #[test]
    fn utf16_lists_are_read() {
        let side = side("utf16");
        let sheet = String::from_utf8(one_track("J\u{fc}rgen".as_bytes(), b"A", "Gr\u{fc}n".as_bytes())).unwrap();
        let markers = crate::export::rx_marker_text(&GOOD[..1]);
        for bytes in [u16::to_le_bytes as fn(u16) -> [u8; 2], u16::to_be_bytes] {
            std::fs::write(side.with_extension("cue"), utf16(&sheet, bytes)).unwrap();
            std::fs::write(side.with_extension("txt"), utf16(&markers, bytes)).unwrap();
            let c = cuts(&side);
            assert_regions(&c, &GOOD[..1]);
            assert_eq!(c.album.as_deref(), Some("J\u{fc}rgen - A"));
            assert_eq!(c.titles, ["Gr\u{fc}n"]);
        }
        done(&side);
    }

    #[test]
    fn a_cue_sheet_without_any_title_gives_no_titles() {
        let side = side("no-titles");
        let text = "FILE \"a.wav\" WAVE\n  TRACK 01 AUDIO\n    INDEX 01 00:05:00\n  TRACK 02 AUDIO\n    INDEX 01 00:32:00\n";
        std::fs::write(side.with_extension("cue"), text).unwrap();
        assert_eq!(cuts(&side).titles, Vec::<String>::new());
        // One title is enough to keep the list. The other track stays empty.
        std::fs::write(side.with_extension("cue"), text.replace("  TRACK 02 AUDIO\n", "  TRACK 02 AUDIO\n    TITLE \"B\"\n")).unwrap();
        assert_eq!(cuts(&side).titles, ["", "B"]);
        done(&side);
    }

    #[test]
    fn stray_markers_without_a_length_are_ignored() {
        let side = side("stray");
        write(&side, &[(2.0, 2.0), GOOD[0], (31.0, 31.0), GOOD[1], (130.0, 130.0)], "T", MARKERS);
        write(&side, &GOOD, "Cue", CUE);
        let c = cuts(&side);
        assert_regions(&c, &GOOD);
        assert_eq!(c.titles, ["Cue 1", "Cue 2"]);
        std::fs::remove_file(side.with_extension("cue")).unwrap();
        write(&side, &[(2.0, 2.0), (31.0, 31.0)], "T", MARKERS);
        assert_eq!(found(&side), Found::Misfit);
        done(&side);
    }

    #[test]
    fn a_cue_file_without_tracks_is_unreadable() {
        let side = side("no-track-line");
        for text in ["", "bought in Leipzig", "TITLE \"Demo\"\nFILE \"a.wav\" WAVE\n"] {
            std::fs::write(side.with_extension("cue"), text).unwrap();
            assert_eq!(found(&side), Found::Unreadable, "{text:?}");
        }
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
            from_markers: true,
            modified: modified.map(Into::into),
        };
        assert_eq!(summary(&saved(5, Some(day(2026))), day(2026)), "5 tracks, Dec 24");
        assert_eq!(summary(&saved(1, Some(day(2025))), day(2026)), "1 track, Dec 24, 2025");
        assert_eq!(summary(&saved(2, None), day(2026)), "2 tracks");
    }
}
