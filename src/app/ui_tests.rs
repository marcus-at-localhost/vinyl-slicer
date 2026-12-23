//! Tests of the window itself: it is drawn by egui_kittest, without a real window, sound
//! device, network or saved settings, and driven through its accessible labels.

use std::sync::{Arc, Mutex};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::frame::Problem;
use super::{ExportStatus, Loaded, Peaks, SlicerApp, Spectro};
use crate::export::Format;
use crate::prefs::Window;
use crate::{audio, detect, faults};

/// A window with the analysed demo side, as after loading a file.
pub(super) fn demo_app() -> SlicerApp {
    let mut app = SlicerApp::fresh(None);
    let a = audio::demo();
    let spectro = Spectro::build(&a);
    app.set_loaded(Loaded { peaks: Peaks::build(&a), analysis: detect::analyse(&a), spectro, audio: a });
    app
}

fn toast_text(app: &SlicerApp) -> &str {
    &app.toast.as_ref().expect("a toast").text
}

/// The window of `app` at `size` in points, with the program's fonts and style.
pub(super) fn window(app: SlicerApp, size: [f32; 2]) -> Harness<'static, SlicerApp> {
    Harness::builder()
        .with_size(size)
        // Off while the text fields have no accessible names (the harness would panic);
        // Task 12 of the redesign turns it on.
        .with_accessibility_check(false)
        .with_context_setup(crate::ui::theme::apply)
        .build_ui_state(|ui, app: &mut SlicerApp| app.draw(ui), app)
}

#[test]
fn the_window_draws_the_demo_side() {
    let mut w = window(demo_app(), [1440.0, 900.0]);
    w.run_steps(3);
    assert!(w.query_by_label("Undo").is_some());
}

#[test]
fn a_click_on_a_label_reaches_the_app() {
    let mut w = window(demo_app(), [1440.0, 900.0]);
    let before = w.state().view_len;
    w.get_by_label("Zoom in").click();
    w.run_steps(3);
    assert!(w.state().view_len < before, "view_len stayed {before}");
}

#[test]
fn a_click_on_play_starts_playing() {
    let mut w = window(demo_app(), [1440.0, 900.0]);
    assert!(!w.state().player.is_playing());
    w.get_by_label("Play").click();
    // Single steps: the window keeps repainting while it plays.
    w.run_steps(3);
    assert!(w.state().player.is_playing());
}

#[test]
fn the_test_window_ignores_what_is_saved_on_this_machine() {
    let app = demo_app();
    assert!(app.updates.offline, "no update check, no saved update settings");
    assert!(app.token.is_none() && !app.token_in_user_env, "no Discogs token from the environment or registry");
    assert!(app.tag_opts == crate::discogs::AlbumOptions::default(), "no saved tag choices");
    assert!(app.ffmpeg.is_none(), "no ffmpeg of this machine");
    assert!(app.peaks.is_some() && app.spectro.is_some(), "the waveform and spectrogram can be drawn");
}

/// Every control checks its tooltip and every panel note its length when it is drawn:
/// this draws all of the old sections, with a fault selected and a newer version found.
#[test]
fn all_texts_of_the_window_are_within_their_limits() {
    for found in [true, false] {
        let mut app = demo_app();
        (app.open_detect, app.open_discogs, app.open_save, app.open_faults, app.open_updates) = (true, true, true, true, true);
        for f in [(20.0, 23.6, faults::Kind::Repeat { lag: 1.8 }), (40.0, 40.1, faults::Kind::Thump { db: 12.0 }), (60.0, 61.0, faults::Kind::Manual)] {
            app.faults.push(faults::Fault { start: f.0, end: f.1, kind: f.2, remove: true, xfade_ms: 10.0, score: 0.9 });
        }
        app.selected = Some(1);
        app.settings_pending = true;
        if found {
            app.updates.found = Some(super::updates::demo_found());
        }
        app.record("A step whose name is far too long to fit beside Undo in one tooltip");
        app.edited = true;
        for (i, format) in [(0, Format::Flac), (1, Format::Copy), (2, Format::Flac)] {
            app.selected_fault = Some(i);
            app.format = format;
            let mut w = window(app, [1440.0, 2000.0]);
            w.run_steps(2);
            app = std::mem::replace(w.state_mut(), SlicerApp::fresh(None));
        }
    }
}

/// A folder of its own for one test, and the window settings pointed at it.
fn settings_folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("vinyl-slicer-ui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    crate::prefs::TEST_DIR.set(Some(dir.clone()));
    dir
}

#[test]
fn the_view_is_saved_when_the_slider_is_released() {
    let dir = settings_folder("slider");
    let mut app = demo_app();
    app.restore_window();
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    let rail = w.get_by_role(egui::accesskit::Role::Slider).rect();
    w.drag_at(rail.center());
    w.run_steps(2);
    w.hover_at(rail.right_center());
    w.run_steps(2);
    assert_eq!(w.state().spectro_mix, 1.0);
    assert!(!dir.join("window.txt").exists(), "nothing is written while dragging");
    w.drop_at(rail.right_center());
    w.run_steps(2);
    assert_eq!(Window::load().mix, 1.0);
    w.get_by_label("Wave").click();
    w.run_steps(2);
    assert_eq!(Window::load().mix, 0.0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_saved_view_comes_back_but_never_to_a_fresh_window() {
    let dir = settings_folder("restore");
    let saved = Window { mix: 0.25, open_folds: ["own-tags".to_string()].into() };
    saved.save();
    let mut app = demo_app();
    assert_eq!(app.spectro_mix, 0.5);
    app.spectro_mix = 1.0;
    app.save_window();
    assert_eq!(Window::load(), saved, "a fresh window does not save");
    app.restore_window();
    assert_eq!(app.spectro_mix, 0.25);
    assert_eq!(app.open_folds, saved.open_folds);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn no_sound_output_is_a_problem_once() {
    let mut app = demo_app();
    app.player.error = Some("No sound output found".into());
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(2);
    let p = w.state().problem.as_ref().unwrap();
    assert_eq!(p.what, "No sound output found");
    assert_eq!(p.fix, "Connect a device, then press Play.");
    assert!(w.query_by_label("No sound output found").is_some());
    assert!(w.query_by_label("Connect a device, then press Play.").is_some());
    w.get_by_label("Dismiss").click();
    w.run_steps(3);
    assert!(w.state().problem.is_none());
    assert!(w.query_by_label("No sound output found").is_none());
    // The next Play fails again, which is what the player does then.
    w.state_mut().player.error = Some("No sound output found".into());
    w.run_steps(2);
    assert!(w.state().problem.is_some());
}

#[test]
fn a_toast_goes_away_after_its_time() {
    let mut app = demo_app();
    app.toast("Cut list saved");
    // A quarter of a second per step.
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(8);
    assert!(w.query_by_label("Cut list saved").is_some());
    w.run_steps(8);
    assert!(w.query_by_label("Cut list saved").is_none());
    assert!(w.state().toast.is_none());
}

#[test]
fn a_toast_is_never_longer_than_40_characters() {
    let mut app = demo_app();
    app.titles[1].push('x');
    app.record("A step whose name is far too long to fit into a short message");
    app.undo();
    let text = toast_text(&app);
    assert_eq!(text.chars().count(), 40);
    assert!(text.starts_with("Undone: A step whose") && text.ends_with('…'), "{text}");
}

#[test]
fn opening_a_side_says_what_was_found() {
    let text = toast_text(&demo_app()).to_owned();
    assert!(text.contains("tracks") && text.chars().count() <= 40, "{text}");
}

#[test]
fn a_side_that_cannot_be_opened_is_a_problem_until_one_opens() {
    let mut app = demo_app();
    let slot = Arc::new(Mutex::new(Some(Err("Side B.opus: opus files need ffmpeg.".to_string()))));
    app.loading = Some(("Side B.opus".into(), slot));
    app.poll_jobs();
    let p = app.problem.as_ref().unwrap();
    assert_eq!((p.what.as_str(), p.fix.as_str()), ("Can't open Side B.opus", "Opus files need ffmpeg."));
    let a = audio::demo();
    let spectro = Spectro::build(&a);
    app.set_loaded(Loaded { peaks: Peaks::build(&a), analysis: detect::analyse(&a), spectro, audio: a });
    assert!(app.problem.is_none());
}

/// The demo side as if it had been opened from `folder`.
fn app_with_file(folder: &std::path::Path) -> SlicerApp {
    let mut app = demo_app();
    let mut a = audio::demo();
    a.path = Some(folder.join("Side A.wav"));
    app.audio = Some(Arc::new(a));
    app
}

#[test]
fn a_saved_cut_list_is_a_toast_and_a_failed_one_a_problem() {
    let dir = settings_folder("cutlist");
    let mut app = app_with_file(&dir.join("missing"));
    app.toast = None;
    app.save_cut_list();
    let p = app.problem.as_ref().unwrap();
    assert_eq!(p.what, "Cut list not saved");
    assert!(!p.fix.is_empty());
    assert!(app.toast.is_none(), "a failed save is never a toast");
    let mut app = app_with_file(&dir);
    app.problem = Some(Problem { what: "Cut list not saved".into(), fix: String::new() });
    app.save_cut_list();
    assert_eq!(toast_text(&app), "Cut list saved");
    assert!(app.problem.is_none(), "solved");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_finished_export_is_a_toast_and_a_stopped_one_a_problem() {
    let done = |error: Option<&str>| {
        let status = ExportStatus { done: 6, total: 6, error: error.map(Into::into), finished: true, ext: "flac".into(), ..Default::default() };
        let mut app = demo_app();
        app.toast = None;
        app.export_job = Some(Arc::new(Mutex::new(status)));
        app.poll_jobs();
        app
    };
    let app = done(None);
    assert_eq!(toast_text(&app), "Exported, 6 FLAC files");
    assert!(app.problem.is_none());
    let app = done(Some("01.flac: the disk is full"));
    let p = app.problem.as_ref().unwrap();
    assert_eq!((p.what.as_str(), p.fix.as_str()), ("Export stopped", "01.flac: the disk is full"));
    assert!(app.toast.is_none());
}

#[test]
fn a_time_that_cannot_be_read_is_a_problem_until_one_can() {
    let mut app = demo_app();
    app.type_start(1, "soon");
    assert_eq!(app.problem.as_ref().unwrap().what, "\"soon\" is not a time");
    app.type_start(1, "0:40");
    assert!(app.problem.is_none());
}

#[test]
fn found_faults_are_a_short_toast() {
    let mut app = demo_app();
    let fault = |start: f64, kind| faults::Fault { start, end: start + 0.5, kind, remove: true, xfade_ms: 10.0, score: 0.9 };
    let found = vec![fault(20.0, faults::Kind::Repeat { lag: 0.5 }), fault(40.0, faults::Kind::Thump { db: 12.0 })];
    app.fault_job = Some(Arc::new(Mutex::new((1.0, Some(found)))));
    app.poll_faults();
    assert_eq!(toast_text(&app), "Found 1 skip, 1 thump");
    app.add_fault(20.1, 20.2);
    assert_eq!(toast_text(&app), "Already marked");
}

#[test]
fn the_message_after_opening_drops_whole_parts_that_do_not_fit() {
    assert_eq!(super::found_text(5, 0, 0, 0), "5 tracks found");
    assert_eq!(super::found_text(5, 2, 5, 1), "5 tracks, 2 to check · 5 names · 1 fault");
    assert_eq!(super::found_text(24, 12, 24, 12), "24 tracks, 12 to check · 24 names");
    assert_eq!(super::found_text(1, 0, 1, 0), "1 track found · 1 name");
}
