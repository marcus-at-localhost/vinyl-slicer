//! Tests of the window itself: it is drawn by egui_kittest, without a real window, sound
//! device, network or saved settings, and driven through its accessible labels.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::dialogs::Dialog;
use super::frame::{About, Dot, Problem, Tool};
use super::save::Leave;
use super::{ExportStatus, Loaded, Peaks, SlicerApp, Spectro};
use crate::export::Format;
use crate::prefs::Window;
use crate::ui::theme::{alpha, color};
use crate::{audio, detect, faults};

/// The analysed demo side as if it had been opened from `path`.
fn demo_side_at(path: &std::path::Path) -> Loaded {
    let mut side = super::demo_side(false).0;
    side.audio.path = Some(path.to_path_buf());
    side
}

/// A window with the analysed demo side, as after loading a file.
pub(super) fn demo_app() -> SlicerApp {
    let mut app = SlicerApp::fresh(None);
    app.set_loaded(super::demo_side(false).0);
    app
}

fn toast_text(app: &SlicerApp) -> &str {
    &app.toast.as_ref().expect("a toast").text
}

/// The window of `app` at `size` in points, with the program's fonts and style.
pub(super) fn window(app: SlicerApp, size: [f32; 2]) -> Harness<'static, SlicerApp> {
    Harness::builder()
        .with_size(size)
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
/// this draws every panel and dialog, with a fault selected and a newer version found.
#[test]
fn all_texts_of_the_window_are_within_their_limits() {
    for found in [true, false] {
        let mut app = demo_app();
        for f in [(20.0, 23.6, faults::Kind::Repeat { lag: 1.8 }), (40.0, 40.1, faults::Kind::Thump { db: 12.0 }), (60.0, 61.0, faults::Kind::Manual)] {
            app.faults.push(faults::Fault { start: f.0, end: f.1, kind: f.2, remove: true, xfade_ms: 10.0, score: 0.9 });
        }
        app.selected = Some(1);
        if found {
            app.updates.found = Some(super::updates::demo_found());
        }
        app.record("A step whose name is far too long to fit beside Undo in one tooltip");
        app.edited = true;
        // One window for all views: setting one up costs more than drawing it.
        let mut w = window(app, [1440.0, 2000.0]);
        let views = [
            (Some(Tool::Split), None),
            (Some(Tool::Repair), Some(Dialog::Export)),
            (Some(Tool::Titles), Some(Dialog::Settings)),
            (Some(Tool::Info), Some(Dialog::Unsaved(Leave::Close))),
            (Some(Tool::Info), Some(Dialog::Licenses)),
        ];
        for (i, format) in [(0, Format::Flac), (1, Format::Copy), (2, Format::Flac)] {
            for (tool, dialog) in &views {
                let app = w.state_mut();
                app.tool = *tool;
                app.dialog = dialog.clone();
                app.selected_fault = Some(i);
                app.format = format;
                w.run_steps(2);
            }
        }
    }
}

/// A folder of its own for one test, and the window settings pointed at it.
fn settings_folder(name: &str) -> std::path::PathBuf {
    let dir = crate::test_dir::folder(&format!("ui-{name}"));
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
    let rail = w.get_by_label("Wave to Spectrum").rect();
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

/// What `audio::load` says about a file that is no audio, on a machine without ffmpeg
/// (or with one that fails on it).
fn load_error(dir: &std::path::Path, ffmpeg: &str) -> String {
    let path = dir.join("Side B.opus");
    std::fs::write(&path, [0x55u8; 4096]).unwrap();
    audio::load_with(&path, |_| Err(ffmpeg.to_string())).err().unwrap()
}

fn fail_to_open(app: &mut SlicerApp, error: String) {
    app.loading = Some(("Side B.opus".into(), Arc::new(Mutex::new(Some(Err(error))))));
    app.poll_jobs();
}

fn open_demo_again(app: &mut SlicerApp) {
    app.set_loaded(super::demo_side(false).0);
}

#[test]
fn a_side_that_cannot_be_opened_is_a_problem_until_one_opens() {
    let dir = settings_folder("open");
    let mut app = demo_app();
    fail_to_open(&mut app, load_error(&dir, "ffmpeg not found"));
    let p = app.problem.as_ref().unwrap();
    assert_eq!(p.what, "Can't open Side B.opus");
    assert_eq!(p.fix, "This format needs ffmpeg, a free helper program.");
    assert!(p.cause.starts_with("Can't recognize the audio format"), "{}", p.cause);
    open_demo_again(&mut app);
    assert!(app.problem.is_none());

    // What ffmpeg says can hold the whole path: it is the cause, not the visible text.
    let long = format!("ffmpeg cannot read the file: {}: Invalid data", dir.join("Side B.opus").display());
    fail_to_open(&mut app, load_error(&dir, &long));
    let p = app.problem.as_ref().unwrap();
    assert_eq!(p.fix, "The file may be damaged or not audio. Try another file.");
    assert!(!p.fix.contains(&dir.display().to_string()), "{}", p.fix);
    assert!(p.cause.contains(&long), "{}", p.cause);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn opening_another_side_clears_only_what_it_solves() {
    let mut app = demo_app();
    app.report(About::Browser, "Can't open the browser", "Open the page by hand.");
    open_demo_again(&mut app);
    assert!(app.problem.is_some(), "another side does not repair the browser");

    app.type_start(1, "soon");
    open_demo_again(&mut app);
    assert!(app.problem.is_none(), "the time was typed for the side before");

    app.add_fault(50.0, 51.0);
    app.report(About::Repeat { start: 50.0, end: 51.0 }, "No clear repeat here", "Listen to the join.");
    open_demo_again(&mut app);
    assert!(app.problem.is_none());
}

#[test]
fn no_clear_repeat_goes_when_the_edge_of_that_fault_changes() {
    let mut app = demo_app();
    app.add_fault(20.0, 21.0);
    app.add_fault(50.0, 51.0);
    app.report(About::Repeat { start: 50.0, end: 51.0 }, "No clear repeat here", "Listen to the join.");
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(2);
    w.state_mut().set_fault_edge(0, true, 22.0);
    w.run_steps(2);
    assert!(w.state().problem.is_some(), "another fault was changed");
    w.state_mut().set_fault_edge(1, true, 51.5);
    w.run_steps(2);
    assert!(w.state().problem.is_none());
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
fn a_save_is_a_toast_and_solves_the_problem_before() {
    let dir = settings_folder("cutlist");
    let mut app = app_with_file(&dir);
    app.problem = Some(Problem { about: About::Save, what: "Side A.cue not saved".into(), fix: String::new(), cause: String::new(), needs_ffmpeg: None });
    app.save(&egui::Context::default(), None);
    assert_eq!(toast_text(&app), "Saved, 3 files");
    assert!(app.problem.is_none(), "solved");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The window takes the result of an export of the side it shows.
fn take_export(app: &mut SlicerApp, status: ExportStatus) {
    let status = ExportStatus { side_no: app.side_no, ..status };
    app.export_job = Some(Arc::new(Mutex::new(status)));
    app.poll_export(&egui::Context::default());
}

#[test]
fn a_finished_export_is_a_toast_and_a_stopped_one_a_problem() {
    let done = |error: Option<&str>| {
        let status = ExportStatus { done: 6, total: 6, error: error.map(Into::into), finished: true, ext: "flac".into(), ..Default::default() };
        let mut app = demo_app();
        app.toast = None;
        take_export(&mut app, status);
        app
    };
    let app = done(None);
    assert_eq!(toast_text(&app), "Exported, 6 FLAC files");
    assert!(app.problem.is_none());
    let app = done(Some("01.flac: the disk is full"));
    let p = app.problem.as_ref().unwrap();
    assert_eq!((p.what.as_str(), p.cause.as_str()), ("Export stopped", "01.flac: the disk is full"));
    assert_eq!(p.fix, "Check the target folder and free space, then export again.");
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
    assert_eq!(toast_text(&app), "Already marked here");
    let again = vec![fault(20.0, faults::Kind::Repeat { lag: 0.5 })];
    app.fault_job = Some(Arc::new(Mutex::new((1.0, Some(again)))));
    app.poll_faults();
    assert_eq!(toast_text(&app), "Nothing new found");
}

#[test]
fn the_message_after_opening_drops_whole_parts_that_do_not_fit() {
    assert_eq!(super::found_text(5, 0, 0, 0), "5 tracks found");
    assert_eq!(super::found_text(5, 2, 5, 1), "5 tracks, 2 to check · 5 names · 1 fault");
    assert_eq!(super::found_text(24, 12, 24, 12), "24 tracks, 12 to check · 24 names");
    assert_eq!(super::found_text(1, 0, 1, 0), "1 track found · 1 name");
}

// ------------------------------------------------------------------ the frame

fn button<'a>(w: &'a Harness<'static, SlicerApp>, name: &'a str) -> egui_kittest::Node<'a> {
    w.get_by_role_and_label(egui::accesskit::Role::Button, name)
}

fn disabled(w: &Harness<'static, SlicerApp>, name: &str) -> bool {
    button(w, name).accesskit_node().is_disabled()
}

#[test]
fn the_strip_opens_one_panel_and_closes_it() {
    let mut w = window(demo_app(), [1440.0, 900.0]);
    w.run_steps(3);
    assert_eq!(w.state().tool, Some(Tool::Split));
    assert!(w.query_by_label("Split again").is_some());
    button(&w, "Repair").click();
    w.run_steps(3);
    assert_eq!(w.state().tool, Some(Tool::Repair));
    assert!(w.query_by_label("Find skips").is_some());
    assert!(w.query_by_label("Split again").is_none(), "one panel at a time");
    button(&w, "Repair").click();
    w.run_steps(3);
    assert_eq!(w.state().tool, None);
    assert!(w.query_by_label("Find skips").is_none());
}

#[test]
fn play_stays_reachable_with_every_panel() {
    for tool in [Some(Tool::Split), Some(Tool::Repair), Some(Tool::Titles), Some(Tool::Info), None] {
        let mut app = demo_app();
        app.tool = tool;
        app.selected = Some(1);
        let mut w = window(app, [960.0, 600.0]);
        w.run_steps(3);
        assert!(!disabled(&w, "Play"), "{tool:?}");
    }
}

#[test]
fn cuts_missing_is_said_in_words() {
    let mut app = demo_app();
    assert_eq!(app.tool_dot(Tool::Split), None);
    app.settings.track_count = 40;
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    assert_eq!(w.state().tool_dot(Tool::Split), Some(Dot::Bad));
    button(&w, "Split, cuts missing");
}

#[test]
fn a_dot_says_that_a_tool_changed_something() {
    let mut app = demo_app();
    for tool in [Tool::Split, Tool::Repair, Tool::Titles, Tool::Info] {
        assert_eq!(app.tool_dot(tool), None, "{tool:?}");
    }
    app.settings.min_gap += 0.1;
    app.add_fault(20.0, 21.0);
    assert_eq!(app.tool_dot(Tool::Split), Some(Dot::Changed));
    assert_eq!(app.tool_dot(Tool::Repair), Some(Dot::Changed));
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    button(&w, "Split, changed");
    button(&w, "Repair, changed");
}

#[test]
fn a_newer_version_is_a_dot_on_settings() {
    let mut app = demo_app();
    let found = super::updates::demo_found();
    let version = found.newer[0].version;
    app.updates.found = Some(found);
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    button(&w, &format!("Settings, version {version} available")).click();
    w.run_steps(3);
    assert_eq!(w.state().dialog, Some(Dialog::Settings));
    assert!(w.query_by_label("New version").is_some() && w.query_by_label(&format!("v{version}")).is_some());
    button(&w, "Download");
    button(&w, "Skip");
    assert!(w.query_all_by_label("Discogs token").next().is_some(), "the Discogs token is here too");
    button(&w, "Cancel").click();
    w.run_steps(3);
    assert_eq!(w.state().dialog, None);
}

#[test]
fn export_opens_its_dialog() {
    let mut w = window(demo_app(), [1440.0, 900.0]);
    w.run_steps(3);
    button(&w, "Export…").click();
    w.run_steps(3);
    assert_eq!(w.state().dialog, Some(Dialog::Export));
    w.key_press(egui::Key::Escape);
    w.run_steps(3);
    assert_eq!(w.state().dialog, None);
}

#[test]
fn keys_do_not_edit_the_side_behind_a_dialog() {
    let mut app = demo_app();
    app.selected = Some(2);
    app.dialog = Some(Dialog::Settings);
    let cuts = app.cuts.len();
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    w.key_press(egui::Key::Delete);
    w.run_steps(3);
    assert_eq!(w.state().cuts.len(), cuts);
}

#[test]
fn the_footer_has_no_instructions() {
    let mut w = window(demo_app(), [1440.0, 900.0]);
    w.run_steps(3);
    for text in ["44.1 kHz, 16-bit, stereo", "No changes", "Wave", "Spectrum"] {
        assert!(w.query_by_label(text).is_some(), "{text}");
    }
    w.state_mut().add_fault(20.0, 21.0);
    w.run_steps(3);
    assert!(w.query_by_label("No changes").is_none(), "something can be undone");

    let mut w = window(demo_app(), [1199.0, 700.0]);
    w.run_steps(3);
    assert!(w.query_by_label("44.1 kHz, 16-bit, stereo").is_none(), "a narrow window drops the format");
}

#[test]
fn clip_stays_until_clicked() {
    let mut app = demo_app();
    app.meter.read([0.5, 0.99], 0.0);
    assert!(!app.meter.clipped);
    app.meter.read([1.0, 0.2], 0.0);
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(20);
    button(&w, "Clip, clipped").click();
    w.run_steps(3);
    button(&w, "Clip");
    assert!(!w.state().meter.clipped);

    w.state_mut().meter.read([1.0, 1.0], 0.0);
    open_demo_again(w.state_mut());
    assert!(!w.state().meter.clipped, "another side starts clear");
}

#[test]
fn the_meter_falls_smoothly_and_then_rests() {
    let mut app = demo_app();
    app.meter.read([0.5, 0.25], 0.0);
    let start = app.meter.db;
    assert!((start[0] + 6.02).abs() < 0.1 && (start[1] + 12.04).abs() < 0.1, "{start:?}");
    app.meter.read([0.0, 0.0], 0.1);
    assert!(app.meter.db[0] < start[0] && app.meter.db[0] > start[0] - 6.0, "{:?}", app.meter.db);
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(40);
    assert!(!w.state().meter.moving(), "{:?}", w.state().meter.db);
    assert!(!w.ctx.has_requested_repaint(), "nothing plays, nothing is redrawn");
}

#[test]
fn the_empty_start_offers_a_side() {
    let mut w = window(SlicerApp::fresh(None), [960.0, 600.0]);
    w.run_steps(3);
    assert!(w.query_by_label("Drop a vinyl recording here").is_some());
    button(&w, "Open recording…");
    button(&w, "Try demo recording");
    for name in ["Play", "Export…", "Save cut list", "Split", "Repair", "Titles", "File info", "Zoom in", "Wave"] {
        assert!(disabled(&w, name), "{name}");
    }
    assert!(!disabled(&w, "Settings"), "updates and the token need no side");
}

#[test]
fn opening_a_side_can_be_canceled() {
    let mut app = SlicerApp::fresh(None);
    app.loading = Some(("Side A.flac".into(), Arc::new(Mutex::new(None))));
    let mut w = window(app, [1440.0, 900.0]);
    // A spinner repaints for as long as it shows.
    w.run_steps(3);
    assert!(w.query_by_label("Opening recording").is_some());
    button(&w, "Cancel").click();
    w.run_steps(3);
    assert!(w.state().loading.is_none());
    assert!(w.query_by_label("Drop a vinyl recording here").is_some());
}

/// The old rows in the panels must not push the panel wider than it is.
#[test]
fn every_panel_keeps_its_width() {
    // Where the waveform ends, with and without a panel.
    let edge = |tool: Option<Tool>| {
        let mut app = demo_app();
        app.add_fault(20.0, 23.0);
        app.faults[0].kind = faults::Kind::Repeat { lag: 1.3 };
        app.selected = Some(1);
        app.tool = tool;
        let mut w = window(app, [1440.0, 900.0]);
        w.run_steps(4);
        w.get_by_label("Waveform").rect().right()
    };
    let without = edge(None);
    for tool in [Tool::Split, Tool::Repair, Tool::Titles, Tool::Info] {
        let taken = without - edge(Some(tool));
        assert!((taken - 280.0).abs() < 2.0, "{tool:?}: the panel takes {taken} points");
    }
}

#[test]
fn nothing_in_the_bars_overlaps_or_is_cut_off() {
    const NAME: &str = "A very long name of a vinyl side that never ends, Side A (remaster, second pressing).flac";
    // The smallest window, the same at 150 % zoom, and the normal one; each also with an
    // export running.
    for (size, exporting) in [[960.0, 600.0], [640.0, 400.0], [1440.0, 900.0]].into_iter().flat_map(|s| [(s, false), (s, true)]) {
        let mut app = demo_app();
        if exporting {
            app.export_job = Some(Arc::new(Mutex::new(ExportStatus { done: 11, total: 24, ..Default::default() })));
        }
        let mut a = audio::demo();
        a.name = NAME.into();
        app.audio = Some(Arc::new(a));
        let mut w = window(app, size);
        w.run_steps(3);
        let mut top = vec!["Open…", "Go to music start", "Play", "Undo", "Redo", "Settings", "Save cut list", "Save options"];
        if exporting {
            top.extend(["Exporting 12 of 24", "Cancel export"]);
            // The name is what gives way, down to nothing.
            if w.query_by_label(NAME).is_some() {
                top.push(NAME);
            }
        } else {
            top.extend([NAME, "Export…"]);
        }
        let mut foot = vec!["Output level", "Clip", "No changes", "Wave", "Wave to Spectrum", "Spectrum", "Zoom out", "Zoom in", "Show all"];
        if size[0] >= 1200.0 {
            foot.push("44.1 kHz, 16-bit, stereo");
        }
        // The time display, named after what it shows.
        let time = format!("{} / {}", super::fmt_time(0.0), super::fmt_time(w.state().duration()));
        top.push(&time);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        for group in [&top[..], &foot[..]] {
            let rects: Vec<_> = group.iter().map(|n| (*n, w.query_by_label(n).unwrap_or_else(|| panic!("{n} at {size:?}")).rect())).collect();
            for (i, (name, r)) in rects.iter().enumerate() {
                assert!(window.contains_rect(*r), "{name} at {size:?}: {r:?}");
                for (other, o) in &rects[i + 1..] {
                    assert!(!r.shrink(0.5).intersects(o.shrink(0.5)), "{name} {r:?} over {other} {o:?} at {size:?}");
                }
            }
        }
    }
}

#[test]
fn a_playback_or_browser_problem_says_what_to_do() {
    let mut app = demo_app();
    app.player.error = Some("The stream type is not supported".into());
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(2);
    let p = w.state().problem.as_ref().unwrap();
    assert_eq!(p.fix, "Check the sound device, then press Play.");
    assert_eq!(p.cause, "The stream type is not supported");

    // Not a web address: fails before anything would be opened.
    w.state_mut().open_link("nowhere");
    let p = w.state().problem.as_ref().unwrap();
    assert_eq!(p.what, "Can't open the browser");
    assert_eq!(p.fix, "Check the default browser, then try again.");
    assert_eq!(p.cause, "Not a web address: nowhere");
}

#[test]
fn a_stopped_export_shows_no_full_path() {
    let error = "01.mp3: ffmpeg: C:\\Users\\someone\\Music\\Side.mp3: D:/out/01.mp3: Invalid argument";
    let status = ExportStatus { error: Some(error.into()), finished: true, ext: "mp3".into(), ..Default::default() };
    let mut app = demo_app();
    take_export(&mut app, status);
    assert_eq!(app.problem.as_ref().unwrap().cause, error);
    let mut w = window(app, [1440.0, 1200.0]);
    w.run_steps(3);
    assert!(w.query_by_label("Export stopped").is_some());
    for part in ["someone", "D:/out"] {
        assert!(w.query_by_label_contains(part).is_none(), "{part}");
    }
}

#[test]
fn the_export_dialog_names_the_folder_without_its_path() {
    let mut app = demo_app();
    app.out_dir = Some(std::env::temp_dir().join("Some Album"));
    app.dialog = Some(Dialog::Export);
    let mut w = window(app, [1440.0, 1200.0]);
    w.run_steps(3);
    assert!(w.query_by_label("Some Album").is_some());
    assert!(w.query_by_label_contains(&std::env::temp_dir().display().to_string()).is_none());
    w.get_by_label("Some Album").hover();
    w.run_steps(30);
    assert!(w.query_by_label_contains(&std::env::temp_dir().display().to_string()).is_some(), "the tooltip");
}

#[test]
fn the_old_side_cannot_be_changed_while_another_opens() {
    let mut app = demo_app();
    app.selected = Some(2);
    app.add_fault(20.0, 21.0);
    app.tool = Some(Tool::Split);
    app.dialog = Some(Dialog::Export);
    app.loading = Some(("Side B.flac".into(), Arc::new(Mutex::new(None))));
    let (cuts, faults) = (app.cuts.len(), app.faults.len());
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    assert_eq!(w.state().dialog, None, "nothing is saved from the side that is going away");
    for name in ["Save cut list", "Save options", "Export…", "Undo", "Redo", "Reset"] {
        assert!(disabled(&w, name), "{name}");
    }
    w.key_press(egui::Key::Delete);
    w.key_press(egui::Key::M);
    w.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::Z);
    w.run_steps(3);
    assert_eq!((w.state().cuts.len(), w.state().faults.len()), (cuts, faults));
    button(&w, "Cancel").click();
    w.run_steps(3);
    for name in ["Export…", "Undo", "Reset"] {
        assert!(!disabled(&w, name), "{name}");
    }
}

#[test]
fn a_clipped_sample_just_before_a_stop_lights_the_clip_light() {
    let mut w = window(demo_app(), [1440.0, 900.0]);
    w.run_steps(3);
    w.state_mut().player.toggle();
    w.run_steps(2);
    // Sent to the output after the last frame, then stopped before the next one.
    w.state_mut().player.put_peaks([1.0, 0.1]);
    w.state_mut().player.toggle();
    w.run_steps(2);
    assert!(w.state().meter.clipped);
}

#[test]
fn an_untouched_side_has_no_split_dot() {
    let mut app = demo_app();
    // Settings the person chose before this side was opened are no change to it.
    app.settings.sensitivity += 0.1;
    open_demo_again(&mut app);
    assert_eq!(app.tool_dot(Tool::Split), None);
    app.settings.sensitivity += 0.1;
    assert_eq!(app.tool_dot(Tool::Split), Some(Dot::Changed));
}

#[test]
fn a_missing_or_locked_file_gets_no_advice_to_install_ffmpeg() {
    let dir = settings_folder("unreadable");
    let check = |path: &std::path::Path| {
        let error = audio::load_with(path, |_| panic!("ffmpeg cannot help with a file that cannot be read")).err().unwrap();
        let mut app = demo_app();
        fail_to_open(&mut app, error);
        let p = app.problem.as_ref().unwrap();
        assert_eq!(p.fix, "Check that the file is there and not in use, then try again.");
        assert!(p.cause.starts_with("Can't read the file: "), "{}", p.cause);
    };
    check(&dir.join("gone.flac"));
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let path = dir.join("held.flac");
        std::fs::write(&path, [0u8; 64]).unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        check(&path);
        drop(held);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn another_side_closes_the_dialogs_and_ends_the_problems_of_the_one_before() {
    for about in [About::Export, About::Save, About::Names] {
        let mut app = demo_app();
        app.report(about, "Failed", "Try again.");
        app.dialog = Some(Dialog::Export);
        open_demo_again(&mut app);
        assert!(app.problem.is_none(), "{about:?}");
        assert_eq!(app.dialog, None);
    }
}

// ------------------------------------------------------------------ the waveform: mouse rules

type Side = Harness<'static, SlicerApp>;

/// The demo side in its window, as a waveform only: the spectrogram is slow to draw in a
/// test build and no mouse rule depends on it.
fn side() -> Side {
    let mut app = demo_app();
    app.spectro_mix = 0.0;
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    w
}

/// Where the time `t` is in the waveform, in the flag strip or in the middle of the lane.
fn at(w: &Side, t: f64, flags: bool) -> egui::Pos2 {
    let r = w.get_by_label("Waveform").rect();
    let x = r.left() + ((t - w.state().view_start) / w.state().view_len) as f32 * r.width();
    egui::pos2(x, if flags { r.top() + 11.0 } else { r.center().y })
}

/// A press and a release in one frame, with the pointer already there.
fn press_release(w: &mut Side, pos: egui::Pos2, button: egui::PointerButton) {
    for pressed in [true, false] {
        w.input_mut().events.push(egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE });
    }
    w.step();
}

fn click(w: &mut Side, pos: egui::Pos2, button: egui::PointerButton) {
    w.hover_at(pos);
    w.step();
    press_release(w, pos, button);
}

/// Press at `from`, hold until that is a drag, move to `to`; the button stays down.
fn drag(w: &mut Side, from: egui::Pos2, to: egui::Pos2) {
    w.hover_at(from);
    w.step();
    w.drag_at(from);
    w.run_steps(6);
    w.hover_at(to);
    w.run_steps(2);
}

fn release(w: &mut Side, pos: egui::Pos2) {
    w.drop_at(pos);
    w.run_steps(3);
}

#[test]
fn dragging_a_flag_moves_the_start_and_is_one_step() {
    let mut w = side();
    let before = w.state().slices()[1].0;
    let from = at(&w, before, true) + egui::vec2(8.0, 0.0);
    let to = from + egui::vec2(20.0, 0.0);
    drag(&mut w, from, to);
    release(&mut w, to);
    let after = w.state().slices()[1].0;
    moved_by(&w, before, after, 20.0);
    assert_eq!(w.state().selected, Some(1));
    w.state_mut().undo();
    assert_eq!(toast_text(w.state()), "Undone: Start flag of track 02 moved");
    assert_eq!(w.state().slices()[1].0, before);
}

#[test]
fn a_boundary_line_is_dragged_in_the_lane() {
    let mut w = side();
    let before = w.state().slices()[1].1;
    let from = at(&w, before, false) + egui::vec2(-3.0, 0.0);
    let to = from - egui::vec2(30.0, 0.0);
    drag(&mut w, from, to);
    release(&mut w, to);
    assert!(w.state().slices()[1].1 < before - 2.0, "{:?}", w.state().slices()[1]);
}

#[test]
fn esc_puts_a_dragged_flag_back() {
    let mut w = side();
    let before = w.state().slices()[1].0;
    let from = at(&w, before, true) + egui::vec2(8.0, 0.0);
    drag(&mut w, from, from + egui::vec2(20.0, 0.0));
    w.key_press(egui::Key::Escape);
    w.run_steps(3);
    assert_eq!(w.state().slices()[1].0, before);
}

#[test]
fn shift_drag_marks_a_fault_and_a_plain_drag_pans() {
    let mut w = side();
    let (from, to) = (at(&w, 50.0, false), at(&w, 60.0, false));
    w.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    drag(&mut w, from, to);
    release(&mut w, to);
    w.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    w.run_steps(2);
    let f = &w.state().faults;
    assert_eq!(f.len(), 1);
    assert!((f[0].start - 50.0).abs() < 0.2 && (f[0].end - 60.0).abs() < 0.2, "{f:?}");

    w.state_mut().show_range(40.0, 80.0);
    w.run_steps(2);
    let (from, to) = (at(&w, 70.0, false), at(&w, 65.0, false));
    drag(&mut w, from, to);
    release(&mut w, to);
    assert!((w.state().view_start - 45.0).abs() < 0.5, "{}", w.state().view_start);
    assert_eq!(w.state().faults.len(), 1);
}

#[test]
fn a_bracket_is_dragged_and_wins_over_a_track_line() {
    let mut w = side();
    let line = w.state().slices()[1].0;
    w.state_mut().add_fault(line, line + 10.0);
    w.run_steps(2);
    let from = at(&w, line, false) + egui::vec2(2.0, 0.0);
    let to = from + egui::vec2(20.0, 0.0);
    drag(&mut w, from, to);
    release(&mut w, to);
    assert_eq!(w.state().slices()[1].0, line, "the track line stays");
    assert!(w.state().faults[0].start > line + 2.0, "{:?}", w.state().faults);
    w.state_mut().undo();
    assert_eq!(toast_text(w.state()), "Undone: Fault 01 start moved");
}

#[test]
fn a_click_on_a_fault_selects_it_and_opens_repair() {
    for tool in [Some(Tool::Split), Some(Tool::Titles), None] {
        let mut w = side();
        w.state_mut().add_fault(50.0, 60.0);
        w.state_mut().selected_fault = None;
        w.state_mut().tool = tool;
        w.run_steps(3);
        let p = at(&w, 55.0, false);
        click(&mut w, p, egui::PointerButton::Primary);
        w.run_steps(3);
        assert_eq!(w.state().tool, Some(Tool::Repair), "{tool:?}");
        assert_eq!(w.state().selected_fault, Some(0), "{tool:?}");
        assert!((w.state().player.position() - 45.0).abs() < 0.01, "{}", w.state().player.position());
    }
}

#[test]
fn a_click_elsewhere_or_esc_ends_the_fault_selection() {
    let mut w = side();
    w.state_mut().add_fault(50.0, 60.0);
    w.state_mut().select_fault(Some(0), false);
    w.run_steps(2);
    let p = at(&w, 80.0, false);
    click(&mut w, p, egui::PointerButton::Primary);
    w.run_steps(2);
    assert_eq!(w.state().selected_fault, None);
    assert_eq!(w.state().selected, Some(2), "the click selects the track there");
    assert!((w.state().player.position() - 80.0).abs() < 0.2);
    w.state_mut().select_fault(Some(0), false);
    w.run_steps(2);
    w.key_press(egui::Key::Escape);
    w.run_steps(3);
    assert_eq!(w.state().selected_fault, None);
}

#[test]
fn a_click_on_a_flag_selects_its_track_and_goes_to_its_start() {
    let mut w = side();
    let (start, end) = w.state().slices()[3];
    let p = at(&w, end, true) - egui::vec2(8.0, 0.0);
    click(&mut w, p, egui::PointerButton::Primary);
    w.run_steps(2);
    assert_eq!(w.state().selected, Some(3));
    assert!((w.state().player.position() - start).abs() < 0.01);
}

#[test]
fn a_double_click_splits_the_track() {
    let mut w = side();
    let cuts = w.state().cuts.len();
    let p = at(&w, 80.0, false);
    click(&mut w, p, egui::PointerButton::Primary);
    // The next frame, well within the time of a double click.
    press_release(&mut w, p, egui::PointerButton::Primary);
    w.run_steps(3);
    assert_eq!(w.state().cuts.len(), cuts + 1);
    assert!(w.state().cuts.iter().any(|c| c.manual && (c.pos - 80.0).abs() < 0.2));
}

#[test]
fn a_right_click_on_a_start_flag_joins_the_tracks() {
    let mut w = side();
    let cuts = w.state().cuts.len();
    let start = w.state().slices()[1].0;
    let p = at(&w, start, true) + egui::vec2(8.0, 0.0);
    click(&mut w, p, egui::PointerButton::Secondary);
    w.run_steps(3);
    assert_eq!(w.state().cuts.len(), cuts - 1);
}

#[test]
fn the_wheel_zooms_around_the_pointer_and_scrolls_sideways() {
    let mut w = side();
    let p = at(&w, 80.0, false);
    w.hover_at(p);
    w.step();
    let wheel = |w: &mut Side, delta: egui::Vec2| {
        w.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: egui::Modifiers::NONE });
        w.run_steps(10);
    };
    let len = w.state().view_len;
    wheel(&mut w, egui::vec2(0.0, 200.0));
    assert!(w.state().view_len < len * 0.8, "{}", w.state().view_len);
    assert!((at(&w, 80.0, false).x - p.x).abs() < 2.0, "the time under the pointer stays");
    let from = w.state().view_start;
    wheel(&mut w, egui::vec2(-100.0, 0.0));
    assert!(w.state().view_start > from, "{from} -> {}", w.state().view_start);
}

#[test]
fn a_click_in_the_overview_moves_the_view() {
    let mut w = side();
    w.state_mut().show_range(0.0, 20.0);
    w.run_steps(2);
    let r = w.get_by_label("Overview").rect();
    click(&mut w, egui::pos2(r.left() + r.width() * 0.5, r.center().y), egui::PointerButton::Primary);
    w.run_steps(2);
    let s = w.state();
    let middle = s.view_start + s.view_len / 2.0;
    assert!((middle - s.duration() / 2.0).abs() < 0.5, "{middle}");
}

// ------------------------------------------------------------------ the waveform: the picture

/// Every shape of the last frame.
fn shapes(w: &Side) -> Vec<egui::Shape> {
    fn add(s: &egui::Shape, into: &mut Vec<egui::Shape>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| add(s, into)),
            s => into.push(s.clone()),
        }
    }
    let mut out = Vec::new();
    w.output().shapes.iter().for_each(|c| add(&c.shape, &mut out));
    out
}

/// The texts painted over the waveform and its flags, each with its rectangle.
fn painted(w: &Side) -> Vec<(String, egui::Rect)> {
    let area = w.get_by_label("Waveform").rect();
    shapes(w)
        .iter()
        .filter_map(|s| match s {
            egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()))),
            _ => None,
        })
        .filter(|(_, r)| area.contains(r.center()))
        .collect()
}

/// The filled rectangles of the last frame that have the color `fill`.
fn filled(w: &Side, fill: egui::Color32) -> Vec<egui::Rect> {
    shapes(w)
        .iter()
        .filter_map(|s| match s {
            egui::Shape::Rect(r) if r.fill == fill => Some(r.rect),
            _ => None,
        })
        .collect()
}

/// The frames drawn with `color`, two points wide.
fn frames(w: &Side) -> Vec<egui::Rect> {
    shapes(w)
        .iter()
        .filter_map(|s| match s {
            egui::Shape::Rect(r) if r.stroke.color == color::FOCUS && r.stroke.width == 2.0 => Some(r.rect),
            _ => None,
        })
        .filter(|r| r.height() > 100.0)
        .collect()
}

#[test]
fn level_curve_labels_show_only_in_split_and_nothing_else_is_written_there() {
    let mut w = side();
    let has = |w: &Side, part: &str| painted(w).iter().any(|(t, _)| t.contains(part));
    assert!(has(&w, "Threshold \u{2212}") && has(&w, "Groove noise \u{2212}"), "{:?}", painted(&w));
    for gone in ["Hz", "Level (", "Track "] {
        assert!(!has(&w, gone), "{gone}: {:?}", painted(&w));
    }
    // Each label sits on a dark backing.
    for (text, r) in painted(&w).iter().filter(|(t, _)| t.starts_with("Threshold") || t.starts_with("Groove")) {
        assert!(filled(&w, color::CANVAS).iter().any(|b| b.contains_rect(*r) && b.height() < 30.0), "{text}");
    }
    for (tool, on) in [(Some(Tool::Repair), true), (None, true), (Some(Tool::Split), false)] {
        w.state_mut().tool = tool;
        w.state_mut().level_on = on;
        w.run_steps(3);
        assert!(!has(&w, "Threshold") && !has(&w, "Groove"), "{tool:?} {on}");
    }
}

#[test]
fn flags_carry_the_track_number_and_the_selected_track_its_times() {
    let mut w = side();
    w.state_mut().selected = Some(2);
    w.run_steps(2);
    let texts: Vec<String> = painted(&w).into_iter().map(|(t, _)| t).collect();
    assert_eq!(texts.iter().filter(|t| *t == "02").count(), 2, "start and end flag: {texts:?}");
    let (start, end) = w.state().slices()[2];
    for t in [start, end] {
        let want = format!("03  {}", super::fmt_time(t));
        assert!(texts.contains(&want), "{want}: {texts:?}");
    }
    // A track too narrow for both keeps the numbers only.
    w.state_mut().add_cut(start + 1.0);
    w.state_mut().selected = Some(2);
    w.run_steps(2);
    let texts: Vec<String> = painted(&w).into_iter().map(|(t, _)| t).collect();
    assert!(!texts.iter().any(|t| t.starts_with("03  ")), "{texts:?}");
}

#[test]
fn the_selection_is_a_tint_and_a_frame_and_dims_nothing_more() {
    let mut w = side();
    let dim = alpha(color::CANVAS, 0.6);
    let tint = alpha(color::ACCENT, 0.2);
    // Without the toast, which has a rectangle of its own.
    w.state_mut().toast = None;
    w.state_mut().selected = None;
    w.run_steps(2);
    let outside = filled(&w, dim);
    assert!(!outside.is_empty(), "outside the tracks is dimmed");
    assert!(frames(&w).is_empty());
    w.state_mut().selected = Some(2);
    w.run_steps(2);
    assert_eq!(filled(&w, dim), outside);
    let lane = |r: &egui::Rect| r.height() > 100.0;
    assert_eq!(filled(&w, tint).iter().filter(|r| lane(r)).count(), 1);
    let f = frames(&w);
    assert_eq!(f.len(), 1);
    let (start, end) = w.state().slices()[2];
    assert!((f[0].left() - at(&w, start, false).x).abs() < 1.0 && (f[0].right() - at(&w, end, false).x).abs() < 1.0, "{f:?}");
}

#[test]
fn a_selected_fault_is_framed_and_a_left_out_one_hatched() {
    let mut w = side();
    w.state_mut().toast = None;
    w.state_mut().add_fault(50.0, 60.0);
    w.state_mut().selected_fault = Some(0);
    w.state_mut().tool = Some(Tool::Repair);
    w.run_steps(3);
    assert_eq!(filled(&w, alpha(color::ACCENT, 0.28)).len(), 1);
    assert_eq!(frames(&w).len(), 1);
    // The hatching: slanted lines in the text color.
    let hatched = |w: &Side| {
        shapes(w).iter().any(|s| matches!(s, egui::Shape::LineSegment { points: [a, b], stroke }
            if stroke.color == color::TEXT && b.x - a.x > 100.0 && a.y - b.y > 100.0))
    };
    assert!(hatched(&w));
    w.state_mut().faults[0].remove = false;
    w.run_steps(2);
    assert!(!hatched(&w));
}

// ------------------------------------------------------------------ flags: widths and hits

/// Where the text `text` is painted in the flag strip.
fn flag_text(w: &Side, text: &str) -> egui::Rect {
    let found = painted(w).into_iter().find(|(t, _)| t == text);
    found.unwrap_or_else(|| panic!("no {text:?} in {:?}", painted(w))).1
}

/// The far end of the time in the selected start (`end`: end) flag of track `i`, which
/// is farther from its line than the 62 points every flag can be grabbed at.
fn far_end(w: &Side, i: usize, end: bool) -> egui::Pos2 {
    let (s, e) = w.state().slices()[i];
    let t = if end { e } else { s };
    let r = flag_text(w, &format!("{:02}  {}", i + 1, super::fmt_time(t)));
    let p = egui::pos2(if end { r.left() + 0.5 } else { r.right() - 0.5 }, r.center().y);
    assert!((p.x - at(w, t, true).x).abs() > 64.0, "{p:?}");
    p
}

fn side_with_selected(i: usize) -> Side {
    let mut w = side();
    w.state_mut().selected = Some(i);
    w.run_steps(2);
    w
}

#[test]
fn a_selected_flag_is_grabbed_over_its_whole_width() {
    for end in [false, true] {
        let mut w = side_with_selected(2);
        let before = w.state().slices()[2];
        let from = far_end(&w, 2, end);
        let to = from + egui::vec2(if end { -10.0 } else { 10.0 }, 0.0);
        let view = w.state().view_start;
        drag(&mut w, from, to);
        release(&mut w, to);
        let after = w.state().slices()[2];
        assert_eq!(w.state().view_start, view, "no pan");
        let (moved, kept) = if end { ((before.1, after.1), (before.0, after.0)) } else { ((before.0, after.0), (before.1, after.1)) };
        assert_eq!(kept.0, kept.1, "end: {end}");
        moved_by(&w, moved.0, moved.1, to.x - from.x);
    }
}

#[test]
fn a_double_click_on_a_flag_adds_no_cut() {
    for end in [false, true] {
        let mut w = side_with_selected(2);
        let cuts = w.state().cuts.len();
        let p = far_end(&w, 2, end);
        click(&mut w, p, egui::PointerButton::Primary);
        press_release(&mut w, p, egui::PointerButton::Primary);
        w.run_steps(3);
        assert_eq!(w.state().cuts.len(), cuts, "end: {end}");
    }
}

#[test]
fn a_right_click_at_the_far_end_of_a_start_flag_joins() {
    let mut w = side_with_selected(2);
    let cuts = w.state().cuts.len();
    let p = far_end(&w, 2, false);
    click(&mut w, p, egui::PointerButton::Secondary);
    w.run_steps(3);
    assert_eq!(w.state().cuts.len(), cuts - 1);
}

/// A side of almost 12 minutes, for times with two minute digits.
#[test]
fn a_flag_with_a_time_after_ten_minutes_is_grabbed_over_its_whole_width() {
    let mut app = demo_app();
    app.spectro_mix = 0.0;
    app.audio = Some(Arc::new(audio::AudioData { rate: 100, channels: 1, samples: Arc::new(vec![0.0; 70_000]), ..audio::demo() }));
    app.side_end = 690.0;
    app.cuts.truncate(1);
    app.cuts[0].pos = 630.0;
    app.cuts[0].pause = Some(630.0);
    app.titles.truncate(2);
    app.view_len = 700.0;
    app.view_start = 0.0;
    app.selected = Some(1);
    app.show_range(560.0, 700.0);
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    let before = w.state().slices()[1].0;
    let from = far_end(&w, 1, false);
    let to = from + egui::vec2(10.0, 0.0);
    drag(&mut w, from, to);
    release(&mut w, to);
    moved_by(&w, before, w.state().slices()[1].0, 10.0);
}

#[test]
fn a_hovered_flag_widens_and_stays_while_the_pointer_is_on_it() {
    let mut w = side();
    let start = w.state().slices()[2].0;
    let timed = format!("03  {}", super::fmt_time(start));
    let shown = |w: &Side| painted(w).iter().any(|(t, _)| *t == timed);
    assert!(!shown(&w));
    let on = at(&w, start, true) + egui::vec2(8.0, 0.0);
    w.hover_at(on);
    w.run_steps(3);
    assert!(shown(&w));
    let r = flag_text(&w, &timed);
    let far = egui::pos2(r.right() - 0.5, r.center().y);
    assert!(far.x - at(&w, start, true).x > 64.0);
    w.hover_at(far);
    for _ in 0..4 {
        w.step();
        assert!(shown(&w), "no flicker");
    }
}

#[test]
fn the_flag_on_top_wins_where_two_overlap() {
    let mut w = side();
    w.state_mut().add_cut(80.0);
    w.state_mut().add_cut(82.0);
    // Two seconds, so the next start flag lies under the selected one.
    w.state_mut().selected = Some(3);
    w.run_steps(2);
    let p = at(&w, 82.0, true) + egui::vec2(6.0, 0.0);
    click(&mut w, p, egui::PointerButton::Primary);
    w.run_steps(2);
    assert_eq!(w.state().selected, Some(3));
}

#[test]
fn a_flag_wins_over_a_boundary_line_in_the_strip_and_the_line_in_the_lane() {
    for in_strip in [true, false] {
        let mut w = side();
        // Track 3 ends early: its start flag reaches past its end line.
        w.state_mut().set_end(2, Some(70.0));
        w.run_steps(2);
        let before = w.state().slices()[2];
        let from = at(&w, 70.0, in_strip) + egui::vec2(4.0, 0.0);
        let to = from + egui::vec2(-6.0, 0.0);
        drag(&mut w, from, to);
        release(&mut w, to);
        let after = w.state().slices()[2];
        assert_eq!((after.0 != before.0, after.1 != before.1), (in_strip, !in_strip), "{before:?} -> {after:?}");
    }
}

#[test]
fn a_narrow_track_drops_the_end_number_first_and_then_the_start_number() {
    // How often the number of track 4 is painted, and whether its start flag has it.
    let numbers = |seconds: f64, selected: bool| {
        let mut w = side();
        w.state_mut().add_cut(80.0);
        w.state_mut().add_cut(80.0 + seconds);
        w.state_mut().selected = selected.then_some(3);
        w.run_steps(2);
        let x = at(&w, 80.0, true).x;
        let found: Vec<bool> = painted(&w).iter().filter(|(t, _)| t == "04").map(|(_, r)| r.left() > x && r.left() < x + 10.0).collect();
        found
    };
    assert_eq!(numbers(12.0, false).len(), 2);
    assert_eq!(numbers(7.0, false), [true], "the start flag keeps its number");
    assert!(numbers(4.5, false).is_empty());
    assert_eq!(numbers(4.5, true).len(), 2, "the selected track keeps its numbers");
}

#[test]
fn a_time_that_does_not_fit_at_the_edge_is_left_out() {
    for end in [false, true] {
        let mut w = side_with_selected(2);
        let (s, e) = w.state().slices()[2];
        // The line of the flag is 3 seconds from the edge it points to.
        let (a, b) = if end { (e - 3.0, e + 60.0) } else { (s - 60.0, s + 3.0) };
        w.state_mut().show_range(a, b);
        w.run_steps(2);
        let texts: Vec<String> = painted(&w).into_iter().map(|(t, _)| t).collect();
        assert!(texts.iter().any(|t| t == "03") && !texts.iter().any(|t| t.starts_with("03  ")), "{end}: {texts:?}");
    }
}

// ------------------------------------------------------------------ hand-set cuts

#[test]
fn a_dragged_or_typed_start_is_set_by_hand() {
    let mut w = side();
    let from = at(&w, w.state().slices()[1].0, true) + egui::vec2(8.0, 0.0);
    let to = from + egui::vec2(12.0, 0.0);
    drag(&mut w, from, to);
    release(&mut w, to);
    assert!(w.state().cuts[0].manual);
    assert_eq!(w.state().track_counts().2, 1, "by hand");
    w.state_mut().type_start(2, "1:06");
    assert!(w.state().cuts[1].manual);

    let mut app = demo_app();
    let same = app.slices()[2].0;
    app.type_start(2, &format!("{same}"));
    app.set_start(2, Some(same));
    assert!(!app.cuts[1].manual, "nothing moved");
    let mut app = demo_app();
    app.set_start(2, Some(same + 0.5));
    app.set_start(2, Some(same));
    app.record_drag("Start flag of track 03 moved");
    assert!(!app.cuts[1].manual && !app.history.can_undo(), "put back");
}

// ------------------------------------------------------------------ level lines

#[test]
fn the_level_curve_has_its_outline_below_and_the_two_levels_differ_in_dashes() {
    let w = side();
    let curve: Vec<(f32, egui::Color32)> = shapes(&w)
        .iter()
        .filter_map(|s| match s {
            egui::Shape::Path(p) if p.points.len() > 500 => match p.stroke.color {
                egui::epaint::ColorMode::Solid(c) => Some((p.stroke.width, c)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(curve, [(3.5, color::CANVAS), (1.5, color::TEXT)]);

    // Level lines: flat segments in the text color, grouped by height.
    let mut rows: Vec<(f32, Vec<(f32, f32)>)> = Vec::new();
    for s in shapes(&w) {
        if let egui::Shape::LineSegment { points: [a, b], stroke } = s {
            if stroke.color == color::TEXT && a.y == b.y && b.x > a.x {
                match rows.iter_mut().find(|r| r.0 == a.y) {
                    Some(r) => r.1.push((a.x, b.x)),
                    None => rows.push((a.y, vec![(a.x, b.x)])),
                }
            }
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let pattern = |r: &[(f32, f32)]| ((r[0].1 - r[0].0).round(), (r[1].0 - r[0].1).round());
    assert_eq!(rows.len(), 2, "{}", rows.len());
    assert_eq!(pattern(&rows[0].1), (9.0, 5.0), "the threshold above is dashed");
    assert_eq!(pattern(&rows[1].1), (2.0, 4.0), "the groove noise below is dotted");
}

// ------------------------------------------------------------------ a drag keeps its distance

/// Press at `from` and move at once by `dx` points: the drag is only recognized there.
fn pull(w: &mut Side, from: egui::Pos2, dx: f32) {
    let to = from + egui::vec2(dx, 0.0);
    w.hover_at(from);
    w.run_steps(2);
    w.drag_at(from);
    w.step();
    w.hover_at(to);
    w.run_steps(2);
    release(w, to);
}

/// That `before` became `after` by as much as `dx` points of the waveform are, within one.
fn moved_by(w: &Side, before: f64, after: f64, dx: f32) {
    let point = w.state().view_len / f64::from(w.get_by_label("Waveform").rect().width());
    let off = (after - before) / point - f64::from(dx);
    assert!(off.abs() <= 1.0, "{before} -> {after}: {off} points off");
}

#[test]
fn a_flag_moves_as_far_as_the_pointer() {
    for (end, dx) in [(false, 30.0), (true, -30.0)] {
        let mut w = side_with_selected(2);
        let before = w.state().slices()[2];
        let from = far_end(&w, 2, end);
        pull(&mut w, from, dx);
        let after = w.state().slices()[2];
        if end {
            moved_by(&w, before.1, after.1, dx);
            assert_eq!(after.0, before.0);
        } else {
            moved_by(&w, before.0, after.0, dx);
            assert_eq!(after.1, before.1);
        }
    }
}

/// Its time shows only while it is hovered, which the pointer may leave before the
/// drag is recognized.
#[test]
fn a_hovered_flag_is_pulled_out_over_its_end() {
    let mut w = side();
    let before = w.state().slices()[2].0;
    w.hover_at(at(&w, before, true) + egui::vec2(8.0, 0.0));
    w.run_steps(3);
    let r = flag_text(&w, &format!("03  {}", super::fmt_time(before)));
    pull(&mut w, egui::pos2(r.right() - 0.5, r.center().y), 30.0);
    moved_by(&w, before, w.state().slices()[2].0, 30.0);
}

#[test]
fn a_boundary_line_and_a_fault_bracket_move_as_far_as_the_pointer() {
    let mut w = side();
    let before = w.state().slices()[1].1;
    let from = at(&w, before, false) - egui::vec2(4.0, 0.0);
    pull(&mut w, from, -30.0);
    moved_by(&w, before, w.state().slices()[1].1, -30.0);

    for end in [false, true] {
        let mut w = side();
        w.state_mut().add_fault(50.0, 60.0);
        w.run_steps(2);
        let before = if end { 60.0 } else { 50.0 };
        let from = at(&w, before, false) + egui::vec2(5.0, 0.0);
        pull(&mut w, from, 30.0);
        let f = &w.state().faults[0];
        moved_by(&w, before, if end { f.end } else { f.start }, 30.0);
    }
}

#[test]
fn a_flag_dragged_back_to_where_it_was_pressed_is_no_step() {
    let mut w = side_with_selected(2);
    let before = w.state().slices()[2];
    let from = far_end(&w, 2, false);
    drag(&mut w, from, from + egui::vec2(30.0, 0.0));
    w.hover_at(from);
    w.run_steps(2);
    release(&mut w, from);
    assert_eq!(w.state().slices()[2], before);
    assert!(!w.state().history.can_undo() && !w.state().cuts[1].manual);
}

// ------------------------------------------------------------------ the track table

const ACTIONS: [&str; 5] = ["Play track", "Play transition", "Show track", "Split at playhead", "Join with previous"];

/// The demo side in a window, with track `i` selected.
fn table_with(i: Option<usize>, size: [f32; 2]) -> Side {
    let mut app = demo_app();
    app.spectro_mix = 0.0;
    app.selected = i;
    let mut w = window(app, size);
    w.run_steps(3);
    w
}

/// Hovers `node` and waits for its tooltip.
fn hover(w: &mut Side, name: &str) {
    w.get_by_label(name).hover();
    w.run_steps(8);
}

#[test]
fn track_actions_stand_once() {
    let w = table_with(Some(2), [1440.0, 900.0]);
    assert_eq!(w.state().slices().len(), 5);
    for name in ACTIONS {
        assert_eq!(w.query_all_by_label(name).count(), 1, "{name}");
    }
}

#[test]
fn the_first_track_has_no_transition() {
    let mut w = table_with(Some(0), [1440.0, 900.0]);
    assert!(disabled(&w, "Play transition") && disabled(&w, "Join with previous"));
    assert!(!disabled(&w, "Play track") && !disabled(&w, "Show track"));
    hover(&mut w, "Play transition");
    assert!(w.query_by_label("Select a later track first").is_some());
}

#[test]
fn without_a_selection_the_track_actions_are_off() {
    let w = table_with(None, [1440.0, 900.0]);
    for name in ACTIONS {
        assert!(disabled(&w, name), "{name}");
    }
}

#[test]
fn the_track_actions_act_on_the_selected_track() {
    let mut w = table_with(Some(2), [1440.0, 900.0]);
    let (s, e) = w.state().slices()[2];

    button(&w, "Show track").click();
    w.run_steps(3);
    let app = w.state();
    assert!(app.view_start <= s && app.view_start + app.view_len >= e && app.view_len < app.duration() / 2.0);

    assert!(disabled(&w, "Split at playhead"), "the playhead is at the start of the side");
    w.state_mut().player.seek((s + e) / 2.0);
    w.run_steps(2);
    button(&w, "Split at playhead").click();
    w.run_steps(3);
    assert_eq!(w.state().slices().len(), 6);
    assert_eq!(w.state().selected, Some(3));

    button(&w, "Join with previous").click();
    w.run_steps(3);
    assert_eq!(w.state().slices().len(), 5);
    assert_eq!(w.state().selected, Some(2));

    button(&w, "Play transition").click();
    w.run_steps(3);
    assert!(w.state().player.is_playing());
    assert!((w.state().player.position() - (s - 4.0)).abs() < 0.5, "{}", w.state().player.position());
    w.state_mut().player.toggle();
    w.run_steps(2);
    button(&w, "Play track").click();
    w.run_steps(3);
    assert!((w.state().player.position() - s).abs() < 0.5, "{}", w.state().player.position());
}

#[test]
fn only_unclear_starts_are_marked() {
    let mut app = demo_app();
    for c in &mut app.cuts {
        c.confidence = 0.9;
    }
    app.cuts[1].confidence = 0.4;
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    assert_eq!(w.query_all_by_label("Check start of track 3").count(), 1);
    hover(&mut w, "Check start of track 3");
    assert!(w.query_by_label("Unclear pause, 40 % sure").is_some());
    hover(&mut w, "Start of track 3");
    assert!(w.query_by_label("Set by hand").is_none());

    w.state_mut().cuts[1].manual = true;
    w.run_steps(3);
    assert!(w.query_by_label("Check start of track 3").is_none());
    w.hover_at(egui::Pos2::ZERO);
    w.run_steps(8);
    hover(&mut w, "Start of track 3");
    assert!(w.query_by_label("Set by hand").is_some());
}

#[test]
fn a_click_on_check_start_shows_the_transition() {
    let mut app = demo_app();
    app.cuts[1].confidence = 0.4;
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    w.get_by_label("Check start of track 3").click();
    w.run_steps(3);
    let app = w.state();
    let s = app.slices()[2].0;
    assert_eq!(app.selected, Some(2));
    assert!((app.view_len - 12.0).abs() < 0.1 && app.view_start < s && app.view_start + app.view_len > s);
}

/// Replaces the text of the field `name` and presses Enter.
fn type_into(w: &mut Side, name: &str, text: &str) {
    w.get_by_label(name).click();
    w.run_steps(3);
    w.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    w.get_by_label(name).type_text(text);
    w.run_steps(2);
    w.key_press(egui::Key::Enter);
    w.run_steps(3);
}

#[test]
fn a_wrong_time_changes_nothing() {
    let mut w = table_with(None, [1440.0, 900.0]);
    let before = w.state().slices();
    for name in ["Start of track 2", "End of track 2"] {
        w.state_mut().problem = None;
        type_into(&mut w, name, "abc");
        assert_eq!(w.state().slices(), before);
        let p = w.state().problem.as_ref().unwrap();
        assert_eq!((p.what.as_str(), p.fix.as_str()), ("\"abc\" is not a time", "Type a time like 3:21.85."));
        assert!(!w.state().history.can_undo());
    }
}

#[test]
fn title_and_times_are_typed_in_the_row() {
    let mut w = table_with(None, [1440.0, 900.0]);
    type_into(&mut w, "Title of track 2", "Second");
    assert_eq!(w.state().titles[1], "Second");
    assert_eq!(w.state().selected, Some(1));
    let s = w.state().slices()[1].0;
    type_into(&mut w, "Start of track 2", &format!("{}", s + 1.0));
    assert!((w.state().slices()[1].0 - (s + 1.0)).abs() < 0.001);
    let e = w.state().slices()[1].1;
    type_into(&mut w, "End of track 2", &format!("{}", e - 1.0));
    assert!((w.state().slices()[1].1 - (e - 1.0)).abs() < 0.001);
    w.state_mut().undo();
    w.state_mut().undo();
    w.state_mut().undo();
    assert_eq!(w.state().titles[1], "Track 02");
    assert!(!w.state().history.can_undo(), "one step for each field");
}

/// The painted texts of the table row that shows `number`, left to right.
fn row_texts(w: &Side, number: &str) -> Vec<(String, egui::Rect)> {
    // Below the title bar: the flags of the waveform carry the same numbers.
    let below = w.get_by_label("Play track").rect().bottom();
    let all: Vec<_> = shapes(w)
        .iter()
        .filter_map(|s| match s {
            // A text cut short shows its `…`, which the text it was laid out from lacks.
            egui::Shape::Text(t) => {
                let shown = if t.galley.elided { format!("{}…", t.galley.text()) } else { t.galley.text().to_owned() };
                Some((shown, t.galley.rect.translate(t.pos.to_vec2())))
            }
            _ => None,
        })
        .filter(|(_, r)| r.top() > below)
        .collect();
    let n = all.iter().find(|(t, _)| t == number).unwrap().1;
    let mut row: Vec<_> = all.into_iter().filter(|(_, r)| (r.center().y - n.center().y).abs() < 8.0 && r.left() >= n.left() - 1.0 && r.right() < n.left() + 700.0).collect();
    row.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
    row
}

#[test]
fn the_texts_of_a_row_share_a_line_and_stay_while_it_is_edited() {
    let mut w = table_with(None, [960.0, 600.0]);
    let tops = |row: &[(String, egui::Rect)]| row.iter().map(|(_, r)| r.top()).collect::<Vec<_>>();
    let check = |row: &[(String, egui::Rect)]| {
        assert!(row.len() >= 5, "{row:?}");
        for (text, r) in row {
            assert!((r.top() - row[0].1.top()).abs() < 0.6, "{text} at {r:?}, {:?}", row[0]);
        }
    };
    let before = [row_texts(&w, "02"), row_texts(&w, "03")];
    check(&before[0]);
    for name in ["Title of track 2", "Start of track 2"] {
        w.get_by_label(name).click();
        w.run_steps(3);
        let now = [row_texts(&w, "02"), row_texts(&w, "03")];
        check(&now[0]);
        for (a, b) in before.iter().zip(&now) {
            let lefts = |row: &[(String, egui::Rect)]| row.iter().map(|(_, r)| r.left()).collect::<Vec<_>>();
            assert_eq!(tops(a), tops(b), "{name}");
            assert_eq!(lefts(a), lefts(b), "{name}");
        }
    }
}

/// The smallest window and the same at 150 % zoom, with the panel open.
#[test]
fn nothing_in_the_table_is_cut_off_in_a_small_window() {
    for size in [[960.0, 600.0], [640.0, 400.0]] {
        let mut app = demo_app();
        app.cuts[0].confidence = 0.4;
        app.titles[1] = "A title that is far too long for any column of this table, and longer still".into();
        app.selected = Some(2);
        app.spectro_mix = 0.0;
        let mut w = window(app, size);
        w.run_steps(4);
        // The panel and the strip take the right of the window.
        let right = size[0] - 328.0;
        let shown = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(right, size[1] - 36.0));
        let mut names: Vec<&str> = ACTIONS.to_vec();
        names.extend(["Title of track 1", "Start of track 1", "End of track 1"]);
        for name in names {
            let r = w.get_by_label(name).rect();
            assert!(shown.contains_rect(r), "{name} at {size:?}: {r:?}");
        }
        // The test window has a margin of 8 points on each side that the program has
        // not, so the column is 16 points narrower here.
        assert!(w.get_by_label("Title of track 1").rect().width() >= 44.0, "{size:?}");
        let row = row_texts(&w, "02");
        assert!(row.iter().any(|(t, _)| t.ends_with('…')), "a long title ends in an ellipsis: {row:?}");
        // Every time lies whole inside its field.
        let (s, e) = w.state().slices()[1];
        for (name, t) in [("Start of track 2", s), ("End of track 2", e)] {
            let field = w.get_by_label(name).rect();
            let text = row.iter().find(|(text, r)| *text == super::fmt_time(t) && field.expand(1.0).contains(r.center())).unwrap().1;
            assert!(field.contains_rect(text), "{name} at {size:?}: {text:?} in {field:?}");
        }
        // The mark of an unclear start is only its icon here; its name stays.
        let mark = w.get_by_label("Check start of track 2").rect();
        assert!(shown.contains_rect(mark) && mark.width() <= 28.0, "{size:?}: {mark:?}");
        let title = w.get_by_label("Title of track 2").rect();
        assert!(title.right() <= w.get_by_label("Start of track 2").rect().left(), "{size:?}");
    }
}

/// The demo side cut into 60 tracks.
fn sixty_tracks() -> Side {
    let mut app = demo_app();
    app.spectro_mix = 0.0;
    let step = (app.side_end - app.side_start) / 60.0;
    let start = app.side_start;
    app.cuts = (1..60).map(|i| start + step * f64::from(i)).map(|t| super::Cut { pos: t, pause: None, confidence: 1.0, manual: false }).collect();
    app.titles = (0..60).map(super::save::placeholder).collect();
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    w
}

/// Whether the row of track `n` is inside the table's rows.
fn row_shows(w: &Side, n: usize) -> bool {
    let top = w.get_by_label("Play track").rect().bottom() + 20.0;
    let r = w.get_by_label(&format!("Title of track {n}")).rect();
    r.top() >= top && r.bottom() <= 900.0 - 36.0
}

#[test]
fn many_tracks_scroll_below_a_fixed_head() {
    let mut w = sixty_tracks();
    let head = w.get_by_label("Play track").rect();
    assert!(row_shows(&w, 1) && !row_shows(&w, 60));

    // Selected in the waveform.
    w.state_mut().select_track(Some(59), false);
    w.run_steps(20);
    assert!(row_shows(&w, 60));
    assert_eq!(w.get_by_label("Play track").rect(), head);

    // The person scrolls away: the table stays where they put it.
    let at = w.get_by_label("Title of track 60").rect().center();
    w.hover_at(at);
    w.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, 2000.0), modifiers: egui::Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
    w.run_steps(20);
    assert!(row_shows(&w, 1) && !row_shows(&w, 60));

    // By keyboard, with nothing focused.
    w.key_press(egui::Key::ArrowUp);
    w.run_steps(20);
    assert_eq!(w.state().selected, Some(58));
    assert!(row_shows(&w, 59));
}

#[test]
fn a_split_or_join_by_key_keeps_the_selected_row_in_view() {
    let mut w = sixty_tracks();
    w.state_mut().select_track(Some(40), false);
    w.run_steps(20);
    let at = w.get_by_label("Title of track 41").rect().center();
    w.hover_at(at);
    w.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, 2000.0), modifiers: egui::Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
    w.run_steps(20);
    assert!(!row_shows(&w, 40), "scrolled away");
    w.key_press(egui::Key::Delete);
    w.run_steps(20);
    assert_eq!(w.state().selected, Some(39));
    assert!(row_shows(&w, 40));
}

#[test]
fn a_start_flag_dragged_past_the_pause_and_back_is_no_step() {
    let mut app = demo_app();
    app.spectro_mix = 0.0;
    // The end of the track before lies well ahead of the pause.
    let gap = app.cuts[1].gap_start();
    app.set_end(1, Some(gap - 6.0));
    app.edited = true;
    app.history.reset(app.doc());
    app.selected = Some(2);
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    let from = far_end(&w, 2, false);
    let point = w.state().view_len / f64::from(w.get_by_label("Waveform").rect().width());
    let dx = ((w.state().slices()[2].0 - (gap - 3.0)) / point) as f32;
    drag(&mut w, from, from - egui::vec2(dx, 0.0));
    assert!(w.state().cuts[1].gap_start() < gap, "the pause begins no later than the track");
    w.hover_at(from);
    w.run_steps(2);
    release(&mut w, from);
    assert_eq!(w.state().cuts[1].gap_start(), gap);
    assert!(!w.state().history.can_undo());
}

// ------------------------------------------------------------------ how early a track may start

/// How a start is moved: typed into its field, or its flag dragged in the waveform.
#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    Typing,
    Dragging,
}

const BOTH: [By; 2] = [By::Typing, By::Dragging];

/// Moves the start of track `i` towards `to`; a dragged flag gets there within a point.
fn move_start(w: &mut Side, by: By, i: usize, to: f64) {
    match by {
        By::Typing => {
            w.state_mut().type_start(i, &format!("{to}"));
            w.run_steps(3);
        }
        By::Dragging => {
            w.state_mut().selected = Some(i);
            w.state_mut().view_start = 0.0;
            w.state_mut().view_len = w.state().duration();
            w.run_steps(3);
            let start = w.state().slices()[i].0;
            let from = at(w, start, true) + egui::vec2(8.0, 0.0);
            let point = w.state().view_len / f64::from(w.get_by_label("Waveform").rect().width());
            pull(w, from, ((to - start) / point) as f32);
        }
    }
}

/// That the start of track `i` is `to`, as exactly as `by` can set it.
fn starts_at(w: &Side, by: By, i: usize, to: f64) {
    let start = w.state().slices()[i].0;
    let off = if by == By::Typing { 0.001 } else { 0.3 };
    assert!((start - to).abs() < off, "{by:?}: track {} starts at {start}, not {to}", i + 1);
}

/// The demo side, waveform only, with `change` made to it as one recorded state.
fn side_of(change: impl FnOnce(&mut SlicerApp)) -> Side {
    let mut app = demo_app();
    app.spectro_mix = 0.0;
    change(&mut app);
    app.history.reset(app.doc());
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(3);
    w
}

/// Splits track 3 in the middle: the new track 4 has no pause before it.
fn split_third(app: &mut SlicerApp) -> f64 {
    let (s, e) = app.slices()[2];
    app.add_cut((s + e) / 2.0);
    (s + e) / 2.0
}

#[test]
fn a_hand_added_cut_moves_earlier() {
    for by in BOTH {
        let mut cut = 0.0;
        let mut w = side_of(|app| cut = split_third(app));
        move_start(&mut w, by, 3, cut - 5.0);
        starts_at(&w, by, 3, cut - 5.0);
        let app = w.state();
        assert_eq!(app.slices()[2].1, app.slices()[3].0, "{by:?}: no pause before it");
        assert_eq!(app.cuts[2].gap_start(), app.cuts[2].pos);
    }
}

#[test]
fn a_hand_added_cut_moved_left_and_back_leaves_no_pause() {
    for by in BOTH {
        let mut cut = 0.0;
        let mut w = side_of(|app| cut = split_third(app));
        for to in [cut - 5.0, cut, cut + 5.0] {
            move_start(&mut w, by, 3, to);
            starts_at(&w, by, 3, to);
            let app = w.state();
            assert_eq!(app.slices()[2].1, app.slices()[3].0, "{by:?} to {to}");
        }
    }
}

#[test]
fn a_gapless_start_moves_earlier() {
    for by in BOTH {
        let mut w = side_of(|app| {
            app.settings.gapless = true;
            app.applied.gapless = true;
        });
        let start = w.state().slices()[2].0;
        move_start(&mut w, by, 2, start - 5.0);
        starts_at(&w, by, 2, start - 5.0);
        assert_eq!(w.state().slices()[1].1, w.state().slices()[2].0, "{by:?}");
    }
}

#[test]
fn a_detected_cut_moves_far_into_the_track_before() {
    for by in BOTH {
        let mut w = side_of(|_| {});
        let to = w.state().slices()[1].0 + 4.0;
        move_start(&mut w, by, 2, to);
        starts_at(&w, by, 2, to);
        assert_eq!(w.state().slices()[1].1, w.state().slices()[2].0, "{by:?}");
    }
}

#[test]
fn a_hand_set_end_before_the_cut_is_trimmed_and_comes_back() {
    for by in BOTH {
        let mut end = 0.0;
        let mut w = side_of(|app| {
            end = app.slices()[1].1 - 1.0;
            app.set_end(1, Some(end));
        });
        let start = w.state().slices()[2].0;
        move_start(&mut w, by, 2, end - 3.0);
        starts_at(&w, by, 2, end - 3.0);
        assert_eq!(w.state().slices()[1].1, w.state().slices()[2].0, "{by:?}: trimmed");
        move_start(&mut w, by, 2, start);
        assert_eq!(w.state().slices()[1].1, end, "{by:?}: back");
    }
}

#[test]
fn a_moved_start_never_leaves_a_track_shorter_than_a_fifth_of_a_second() {
    for by in BOTH {
        let mut w = side_of(|_| {});
        let (before, own) = (w.state().slices()[1], w.state().slices()[2]);
        move_start(&mut w, by, 2, 0.0);
        let s = w.state().slices();
        assert!((s[2].0 - (before.0 + 0.2)).abs() < 1e-9, "{by:?}: {s:?}");
        assert!(s[1].1 - s[1].0 > 0.199, "{by:?}: {s:?}");
        let far = w.state().duration();
        move_start(&mut w, by, 2, far);
        let s = w.state().slices();
        assert!(s[2].1 - s[2].0 > 0.199 && s[2].0 < own.1, "{by:?}: {s:?}");
    }
}

#[test]
fn cut_lists_and_exports_follow_the_table() {
    let dir = settings_folder("follow");
    let mut app = app_with_file(&dir);
    app.sidecar = crate::export::SidecarChoice { cue: false, llc: false, markers: true };
    let cut = split_third(&mut app);
    app.type_start(3, &format!("{}", cut - 5.0));
    let to = app.slices()[0].0 + 4.0;
    app.type_start(1, &format!("{to}"));
    let slices = app.slices();
    let exported: Vec<_> = app.titled_slices().iter().map(|s| (s.start, s.end)).collect();
    assert_eq!(exported, slices);
    app.save(&egui::Context::default(), None);
    let saved = crate::export::parse_rx_markers(&std::fs::read_to_string(dir.join("Side A.txt")).unwrap()).unwrap();
    assert_eq!(saved.len(), slices.len());
    for (a, b) in saved.iter().zip(&slices) {
        assert!((a.0 - b.0).abs() < 0.001 && (a.1 - b.1).abs() < 0.001, "{saved:?} {slices:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_typed_time_that_changes_nothing_is_no_step() {
    let mut app = demo_app();
    let s = app.slices();
    app.type_start(2, &format!("{}", s[2].0));
    app.type_end(2, &format!("{}", s[2].1));
    assert!(!app.edited && !app.history.can_undo() && app.end_overrides.is_empty());
    // Beyond a limit that the time is at already.
    app.type_start(2, "0");
    let at_limit = app.slices();
    app.undo();
    app.type_start(2, "0");
    app.type_start(2, "0");
    assert_eq!(app.slices(), at_limit);
    app.undo();
    assert!(!app.history.can_undo(), "one step");
}

#[test]
fn a_very_long_text_that_is_no_time_is_shortened() {
    let mut app = demo_app();
    app.type_start(1, &"x".repeat(300));
    let what = &app.problem.as_ref().unwrap().what;
    assert!(what.chars().count() <= 40 && what.contains('…'), "{what}");
}

#[test]
fn hand_set_first_starts_and_ends_say_so() {
    let mut w = side_of(|_| {});
    for name in ["Start of track 1", "End of track 2"] {
        w.hover_at(egui::Pos2::ZERO);
        w.run_steps(8);
        hover(&mut w, name);
        assert!(w.query_by_label("Set by hand").is_none(), "{name}");
    }
    let s = w.state().slices();
    w.state_mut().type_start(0, &format!("{}", s[0].0 + 1.0));
    w.state_mut().type_end(1, &format!("{}", s[1].1 - 1.0));
    w.run_steps(3);
    for name in ["Start of track 1", "End of track 2"] {
        w.hover_at(egui::Pos2::ZERO);
        w.run_steps(8);
        hover(&mut w, name);
        assert!(w.query_by_label("Set by hand").is_some(), "{name}");
    }
    w.state_mut().undo();
    w.state_mut().undo();
    w.run_steps(3);
    w.hover_at(egui::Pos2::ZERO);
    w.run_steps(8);
    hover(&mut w, "Start of track 1");
    assert!(w.query_by_label("Set by hand").is_none(), "undone");
}

#[test]
fn the_words_of_a_mark_show_from_a_waveform_area_of_800() {
    // Width of the mark with a waveform area just below and just above 800 points.
    let mark = |width: f32| {
        let mut app = demo_app();
        app.spectro_mix = 0.0;
        app.cuts[1].confidence = 0.4;
        let mut w = window(app, [width, 900.0]);
        w.run_steps(3);
        let area = w.get_by_label("Waveform").rect().width() + 24.0;
        (area, w.get_by_label("Check start of track 3").rect().width())
    };
    let (area, narrow) = mark(1142.0);
    assert!(area < 800.0 && narrow <= 28.0, "{area} {narrow}");
    let (area, wide) = mark(1146.0);
    assert!((800.0..804.0).contains(&area) && wide > 80.0, "{area} {wide}");
}

#[test]
fn a_narrow_table_shows_hours_whole_and_leaves_the_title_room() {
    for (size, end) in [([640.0, 400.0], None), ([640.0, 400.0], Some(5025.67)), ([960.0, 600.0], Some(5025.67))] {
        let mut app = demo_app();
        app.spectro_mix = 0.0;
        app.side_end = end.unwrap_or(app.side_end);
        let n = app.cuts.len() + 1;
        let last = app.slices()[n - 1];
        app.selected = Some(n - 1);
        app.scroll_table_to = Some(n - 1);
        let mut w = window(app, size);
        w.run_steps(20);
        let below = w.get_by_label("Play track").rect().bottom();
        let texts: Vec<_> = shapes(&w)
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Text(t) if t.pos.y > below => Some((t.galley.text().to_owned(), t.galley.elided, t.galley.rect.translate(t.pos.to_vec2()))),
                _ => None,
            })
            .collect();
        let field = w.get_by_label(&format!("End of track {n}")).rect();
        let time = super::fmt_time(last.1);
        let shown = texts.iter().find(|(t, _, r)| *t == time && field.expand(1.0).contains(r.center()));
        let (_, elided, text) = shown.unwrap_or_else(|| panic!("{time} in {texts:?}"));
        assert!(!elided && field.contains_rect(*text), "{time} at {size:?}: {text:?} in {field:?}");
        if end.is_none() {
            let title = w.get_by_label(&format!("Title of track {n}")).rect();
            assert!(title.width() >= 54.0, "{title:?}");
        }
    }
}

// ------------------------------------------------------------------ joining tracks

/// The slices of `before` with tracks `i - 1` and `i` as one.
fn joined(before: &[(f64, f64)], i: usize) -> Vec<(f64, f64)> {
    let mut out = before.to_vec();
    out[i - 1].1 = out[i].1;
    out.remove(i);
    out
}

/// What is exported and written into the cut lists.
fn exported(app: &SlicerApp) -> Vec<(f64, f64)> {
    app.titled_slices().iter().map(|s| (s.start, s.end)).collect()
}

#[test]
fn a_joined_track_ends_where_the_later_one_ended() {
    // In the middle of the side and at its end.
    for i in [2, 4] {
        let mut app = demo_app();
        let before = app.slices();
        app.join_with_previous(i);
        assert_eq!(app.slices(), joined(&before, i), "join {i}");
        assert_eq!(exported(&app), app.slices());
        assert!(app.end_overrides.is_empty(), "the end is still the automatic one: {:?}", app.end_overrides);
        app.undo();
        assert_eq!(app.slices(), before);
    }
    let mut app = demo_app();
    app.join_with_previous(2);
    assert!((app.slices()[1].1 - 103.90).abs() < 0.01, "{:?}", app.slices());
    // So it goes on following the settings.
    app.settings.gapless = true;
    assert_eq!(app.slices()[1].1, app.slices()[2].0);
}

#[test]
fn a_joined_track_keeps_the_hand_set_end_of_the_later_one_only() {
    for i in [2, 4] {
        // Set on the earlier track: gone with the pause it closed.
        let mut app = demo_app();
        let automatic = app.slices();
        app.type_end(i - 1, &format!("{}", automatic[i - 1].1 - 2.0));
        app.join_with_previous(i);
        assert_eq!(app.slices(), joined(&automatic, i), "earlier, join {i}");
        assert!(app.end_overrides.is_empty(), "{:?}", app.end_overrides);

        // Set on the later track: now the end of the joined one.
        let mut app = demo_app();
        app.type_end(i, &format!("{}", automatic[i].1 - 3.0));
        let before = app.slices();
        app.join_with_previous(i);
        assert_eq!(app.slices(), joined(&before, i), "later, join {i}");
        assert_eq!(app.end_overrides.keys().copied().collect::<Vec<_>>(), [i - 1]);
        assert_eq!(exported(&app), app.slices());
        app.undo();
        assert_eq!(app.slices(), before);
        assert_eq!(app.end_overrides.keys().copied().collect::<Vec<_>>(), [i]);
    }
}

#[test]
fn the_hand_set_times_of_later_tracks_move_with_them() {
    let mut app = demo_app();
    let s = app.slices();
    app.set_end(2, Some(s[2].1 - 1.0));
    app.set_end(3, Some(s[3].1 - 2.0));
    app.record("Set");
    let before = app.slices();
    app.join_with_previous(1);
    assert_eq!(app.slices(), joined(&before, 1));
    assert_eq!(app.end_overrides.keys().copied().collect::<Vec<_>>(), [1, 2]);
    app.undo();
    assert_eq!(app.slices(), before);
}

#[test]
fn a_split_and_a_join_give_the_tracks_back() {
    // With the automatic end of the split track, and with one set by hand.
    for by_hand in [false, true] {
        let mut app = demo_app();
        let s = app.slices();
        if by_hand {
            app.type_end(2, &format!("{}", s[2].1 - 3.0));
        }
        app.type_end(3, &format!("{}", s[3].1 - 1.0));
        let before = app.slices();
        let ends = app.end_overrides.clone();
        app.add_cut((before[2].0 + before[2].1) / 2.0);
        assert_eq!(app.slices()[3].1, before[2].1, "the later half ends where the track did");
        app.join_with_previous(3);
        assert_eq!(app.slices(), before, "{by_hand}");
        assert_eq!(app.end_overrides, ends);
    }
}

#[test]
fn a_split_behind_a_hand_set_end_leaves_it_with_the_earlier_track() {
    let mut app = demo_app();
    let s = app.slices();
    app.type_end(2, &format!("{}", s[2].1 - 10.0));
    app.add_cut(s[2].1 - 5.0);
    let now = app.slices();
    assert_eq!(now[2].1, s[2].1 - 10.0);
    assert_eq!(now[3], (s[2].1 - 5.0, s[2].1));
}

// ------------------------------------------------------------------ the found pause

#[test]
fn a_found_pause_survives_its_start_moving_before_it_and_back() {
    for by in BOTH {
        let mut w = side_of(|_| {});
        let (before, gap) = (w.state().slices(), w.state().cuts[1].gap_start());
        move_start(&mut w, by, 2, gap - 3.0);
        starts_at(&w, by, 2, gap - 3.0);
        assert_eq!(w.state().slices()[1].1, w.state().slices()[2].0, "{by:?}: no pause left before the start");
        // A second, separate move back to where it was.
        move_start(&mut w, by, 2, before[2].0);
        starts_at(&w, by, 2, before[2].0);
        assert!((w.state().slices()[1].1 - before[1].1).abs() < 0.001, "{by:?}: {:?} / {before:?}", w.state().slices());
    }
}

// ------------------------------------------------------------------ the Split panel

const NOTE: &str = "Replaces your hand-set cuts.";

fn drawn(app: SlicerApp, size: [f32; 2]) -> Side {
    let mut app = app;
    app.spectro_mix = 0.0;
    let mut w = window(app, size);
    w.run_steps(4);
    w
}

/// Presses the slider `name` at the first share of its rail, moves through the others
/// and lets go.
fn slide(w: &mut Side, name: &str, shares: &[f32]) {
    let r = w.get_by_label(name).rect();
    let at = |s: f32| egui::pos2(r.left() + s * r.width(), r.center().y);
    w.drag_at(at(shares[0]));
    w.run_steps(2);
    for &s in &shares[1..] {
        w.hover_at(at(s));
        w.run_steps(2);
    }
    w.drop_at(at(shares[shares.len() - 1]));
    w.run_steps(3);
}

#[test]
fn the_split_note_appears_only_with_hand_set_cuts() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    assert!(disabled(&w, "Split again"), "already split with these settings");
    // Without hand edits a changed setting splits at once.
    w.state_mut().settings.min_gap += 0.3;
    w.run_steps(3);
    assert!(w.query_by_label(NOTE).is_none() && disabled(&w, "Split again"));
    // Hand-set cuts can be thrown away with the same settings.
    split_third(w.state_mut());
    w.run_steps(3);
    let cuts = w.state().slices();
    assert!(w.query_by_label(NOTE).is_some() && !disabled(&w, "Split again"));
    button(&w, "Split again").click();
    w.run_steps(3);
    assert_eq!(w.state().slices().len(), cuts.len() - 1, "the hand-set cut is gone");
    assert!(w.query_by_label(NOTE).is_none() && disabled(&w, "Split again"));
    w.state_mut().undo();
    w.run_steps(3);
    assert_eq!(w.state().slices(), cuts, "one Undo brings them back");
    // With a changed setting they wait.
    w.state_mut().settings.min_gap += 0.3;
    w.run_steps(3);
    assert!(w.query_by_label(NOTE).is_some() && !disabled(&w, "Split again"));
    assert_eq!(w.state().slices().len(), cuts.len());
}

#[test]
fn missing_pauses_are_a_problem() {
    let mut app = demo_app();
    app.settings.track_count = 40;
    let w = drawn(app, [1440.0, 900.0]);
    let found = w.state().cuts.len();
    assert!(w.query_by_label(&format!("{found} of 39 pauses found")).is_some());
    assert!(w.query_by_label("Double-click the waveform to add a cut.").is_some());
    let w = drawn(demo_app(), [1440.0, 900.0]);
    assert!(w.query_by_label_contains("pauses found").is_none());
}

#[test]
fn one_slider_drag_is_one_step() {
    // With and without hand-set cuts: the setting is never without its step.
    for by_hand in [false, true] {
        let mut app = demo_app();
        if by_hand {
            split_third(&mut app);
        }
        app.history.reset(app.doc());
        let mut w = drawn(app, [1440.0, 900.0]);
        let start = w.state().settings.sensitivity;
        slide(&mut w, "Sensitivity", &[0.4, 0.5, 0.6, 0.7, 0.8]);
        let first = w.state().settings.sensitivity;
        assert!(first > 0.5, "{first}");
        slide(&mut w, "Sensitivity", &[0.8, 0.6, 0.2]);
        assert!(w.state().settings.sensitivity < 0.3);
        w.state_mut().undo();
        assert_eq!(w.state().settings.sensitivity, first, "by hand: {by_hand}");
        w.state_mut().undo();
        assert_eq!(w.state().settings.sensitivity, start);
        assert!(!w.state().history.can_undo(), "by hand: {by_hand}");
    }
}

#[test]
fn a_slider_keeps_the_units_of_the_detection() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    for (name, shown) in [("Track count", "Auto"), ("Sensitivity", "30 %"), ("Shortest pause", "0.80 s"), ("Shortest track", "20 s"), ("Pre-roll", "0.30 s"), ("Post-roll", "0.50 s")] {
        assert_eq!(w.get_by_label(name).value().as_deref(), Some(shown), "{name}");
    }
    w.get_by_label("Sensitivity, type a value").click();
    w.run_steps(3);
    w.event(egui::Event::Text("45".into()));
    w.key_press(egui::Key::Enter);
    w.run_steps(4);
    assert_eq!(w.state().settings.sensitivity, 0.45);
    w.state_mut().undo();
    assert_eq!(w.state().settings.sensitivity, 0.30);
}

#[test]
fn keeping_the_pauses_is_a_step() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    button(&w, "Keep").click();
    w.run_steps(3);
    assert!(w.state().settings.gapless);
    assert_eq!(w.state().slices()[1].1, w.state().slices()[2].0);
    w.state_mut().undo();
    assert!(!w.state().settings.gapless && !w.state().history.can_undo());
}

#[test]
fn reset_brings_the_defaults_back() {
    let mut app = demo_app();
    app.settings.track_count = 3;
    app.settings.sensitivity = 0.5;
    app.settings.gapless = true;
    let mut w = drawn(app, [1440.0, 900.0]);
    let changed = w.state().settings.clone();
    let cuts = w.state().cuts.len();
    button(&w, "Reset").click();
    w.run_steps(3);
    assert!(w.state().settings == detect::Settings::default());
    assert_eq!(w.state().tool_dot(Tool::Split), None);
    w.state_mut().undo();
    w.run_steps(3);
    assert!(w.state().settings == changed);
    assert_eq!(w.state().cuts.len(), cuts);
}

#[test]
fn reset_keeps_hand_set_cuts_and_says_that_split_again_replaces_them() {
    let mut app = demo_app();
    app.settings.sensitivity = 0.5;
    app.redetect("Detected again");
    split_third(&mut app);
    let cuts = app.cuts.len();
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Reset").click();
    w.run_steps(3);
    assert_eq!(w.state().cuts.len(), cuts);
    assert!(w.query_by_label(NOTE).is_some());
    w.state_mut().undo();
    assert_eq!(w.state().settings.sensitivity, 0.5);
}

#[test]
fn level_and_threshold_can_be_turned_off() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    w.get_by_label("Level and threshold").click();
    w.run_steps(3);
    assert!(!w.state().show_level());
}

fn split_again(w: &Side) -> egui::Rect {
    button(w, "Split again").rect()
}

#[test]
fn split_fits_900_and_its_last_section_is_pinned_below() {
    for count in [0, 40] {
        let mut app = demo_app();
        app.settings.track_count = count;
        let w = drawn(app, [1440.0, 900.0]);
        let level = w.get_by_label("Level and threshold").rect();
        let button = split_again(&w);
        assert!(button.top() > level.bottom() && button.bottom() <= 900.0 - 36.0, "{button:?}");
    }
    // The smallest window, and the same at 150 % zoom.
    for size in [[960.0, 600.0], [640.0, 400.0]] {
        let mut w = drawn(demo_app(), size);
        let at = split_again(&w);
        assert!(at.bottom() <= size[1] - 36.0 && at.bottom() > size[1] - 36.0 - 30.0, "{size:?}: {at:?}");
        scroll_panel(&mut w, -3000.0);
        assert_eq!(split_again(&w), at, "it stays");
        let level = w.get_by_label("Level and threshold").rect();
        assert!(level.bottom() <= at.top() && level.top() >= 44.0 + 32.0, "{size:?}: {level:?} / {at:?}");
    }
}

fn scroll_panel(w: &mut Side, dy: f32) {
    let width = w.ctx.content_rect().width();
    w.hover_at(egui::pos2(width - 48.0 - 10.0, 150.0));
    w.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, dy), modifiers: egui::Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
    w.run_steps(20);
}

// ------------------------------------------------------------------ the Repair panel

/// The demo side with a skip and a thump in it, as Find skips marks them.
fn damaged_app() -> SlicerApp {
    let mut app = demo_app();
    let (side, found) = super::demo_side(true);
    app.set_loaded(side);
    app.faults = found;
    app.history.reset(app.doc());
    app.tool = Some(Tool::Repair);
    app
}

fn repair_app(spans: &[(f64, f64)]) -> SlicerApp {
    let mut app = demo_app();
    app.faults = spans.iter().map(|&(a, b)| faults::Fault::manual(a, b)).collect();
    app.history.reset(app.doc());
    app.tool = Some(Tool::Repair);
    app
}

#[test]
fn a_skip_shows_plays_and_match() {
    let app = damaged_app();
    let thump = app.faults.iter().position(|f| f.lag().is_none()).unwrap();
    let mut w = drawn(app, [1440.0, 900.0]);
    w.state_mut().select_fault(Some(1 - thump), false);
    w.run_steps(3);
    let score = w.state().faults[1 - thump].score;
    for text in ["Plays", "3 times", "Match", &format!("{:.0} %", score * 100.0)] {
        assert!(w.query_by_label(text).is_some(), "{text}");
    }
    assert!(w.query_by_label("Above music").is_none());
    for name in ["Recorded", "Repaired", "Close-up", "Remove mark", "Mark at playhead", "Find skips"] {
        button(&w, name);
    }
    for name in ["Start", "End", "Crossfade", "Leave out"] {
        assert!(w.query_by_label(name).is_some(), "{name}");
    }
    w.state_mut().select_fault(Some(thump), false);
    w.run_steps(3);
    assert!(w.query_by_label("Above music").is_some());
    assert!(w.query_by_label("Plays").is_none() && w.query_by_label("Match").is_none());
}

#[test]
fn a_skip_off_the_turn_can_be_fitted() {
    let app = damaged_app();
    let i = app.faults.iter().position(|f| f.lag().is_some()).unwrap();
    let mut w = drawn(app, [1440.0, 900.0]);
    w.state_mut().select_fault(Some(i), false);
    w.run_steps(3);
    assert!(w.query_by_label("Fit to 2 turns").is_none());
    let end = w.state().faults[i].end;
    w.state_mut().set_fault_edge(i, true, end + 0.3);
    w.run_steps(3);
    button(&w, "Fit to 2 turns").click();
    w.run_steps(3);
    assert!((w.state().faults[i].end - end).abs() < 0.01);
}

#[test]
fn bypass_plays_as_recorded() {
    let mut w = drawn(repair_app(&[(20.0, 21.0)]), [1440.0, 900.0]);
    assert_eq!(w.state().player.skips().len(), 1);
    button(&w, "Bypass").click();
    w.run_steps(3);
    assert!(w.state().bypass && w.state().player.skips().is_empty());
    button(&w, "Bypass").click();
    w.run_steps(3);
    assert_eq!(w.state().player.skips().len(), 1);
}

#[test]
fn the_tiles_say_what_is_playing() {
    let mut app = repair_app(&[(20.0, 21.0)]);
    app.selected_fault = Some(0);
    app.selected = Some(1);
    let mut w = drawn(app, [1440.0, 900.0]);
    let on = |w: &Side, name: &str| button(w, name).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    assert!(!on(&w, "Recorded") && !on(&w, "Repaired"));
    button(&w, "Recorded").click();
    w.run_steps(3);
    assert!(on(&w, "Recorded") && !on(&w, "Repaired"));
    assert!(w.state().player.skips().is_empty(), "as recorded");
    assert!((w.state().player.position() - 15.0).abs() < 0.001, "from 5 s before");
    button(&w, "Repaired").click();
    w.run_steps(3);
    assert!(on(&w, "Repaired") && !on(&w, "Recorded"));
    assert_eq!(w.state().player.skips().len(), 1);
    // Something else is played: neither is.
    button(&w, "Play track").click();
    w.run_steps(3);
    assert!(w.state().player.is_playing() && !on(&w, "Repaired") && !on(&w, "Recorded"));
    button(&w, "Repaired").click();
    w.run_steps(3);
    button(&w, "Repaired").click();
    w.run_steps(3);
    assert!(!w.state().player.is_playing() && !on(&w, "Repaired"), "a second click stops the loop");
    button(&w, "Close-up").click();
    w.run_steps(3);
    assert!((w.state().view_len - 5.0).abs() < 0.001, "the fault and its surroundings");
}

#[test]
fn each_crossfade_drag_is_one_step() {
    let mut app = repair_app(&[(20.0, 21.0)]);
    app.selected_fault = Some(0);
    let mut w = drawn(app, [1440.0, 900.0]);
    assert_eq!(w.get_by_label("Crossfade").value().as_deref(), Some("10 ms"));
    slide(&mut w, "Crossfade", &[0.5, 0.6, 0.7]);
    let first = w.state().faults[0].xfade_ms;
    slide(&mut w, "Crossfade", &[0.7, 0.9]);
    assert!(w.state().faults[0].xfade_ms > first && first > 10.0);
    w.state_mut().undo();
    assert_eq!(w.state().faults[0].xfade_ms, first);
    w.state_mut().undo();
    assert_eq!(w.state().faults[0].xfade_ms, 10.0);
    assert!(!w.state().history.can_undo());
}

fn job(app: &mut SlicerApp) -> super::repairs::FaultSlot {
    let slot: super::repairs::FaultSlot = Arc::new(Mutex::new((0.3, None)));
    app.fault_job = Some(slot.clone());
    slot
}

#[test]
fn find_skips_can_be_canceled() {
    let mut app = repair_app(&[]);
    let slot = job(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("Find skips").is_none(), "progress in its place");
    assert!(!disabled(&w, "Mark at playhead") && !disabled(&w, "Play"));
    button(&w, "Cancel").click();
    w.run_steps(3);
    assert!(w.state().fault_job.is_none());
    slot.lock().unwrap().1 = Some(vec![faults::Fault::manual(20.0, 21.0)]);
    w.run_steps(3);
    assert!(w.state().faults.is_empty() && w.state().toast.as_ref().is_none_or(|t| !t.text.starts_with("Found")));
    button(&w, "Find skips");
}

#[test]
fn another_side_cancels_the_search() {
    let mut app = demo_app();
    let slot = job(&mut app);
    open_demo_again(&mut app);
    assert!(app.fault_job.is_none());
    slot.lock().unwrap().1 = Some(vec![faults::Fault::manual(20.0, 21.0)]);
    app.poll_faults();
    assert!(app.faults.is_empty());
}

#[test]
fn a_fault_list_that_cannot_be_loaded_is_a_problem() {
    let dir = settings_folder("faultlist");
    let mut app = app_with_file(&dir);
    app.add_fault(20.0, 21.0);
    let folder = dir.display().to_string();
    for (name, content) in [("gone.txt", None), ("notes.txt", Some("no list"))] {
        let path = dir.join(name);
        if let Some(c) = content {
            std::fs::write(&path, c).unwrap();
        }
        app.load_faults_from(&path);
        let p = app.problem.as_ref().unwrap();
        assert_eq!(p.what, "Can't load the fault list");
        assert_eq!(p.fix, format!("Check {name}, then load it again."));
        assert!(!p.what.contains(&folder) && !p.fix.contains(&folder) && !p.cause.is_empty());
        assert_eq!(app.faults.len(), 1, "the marks stay");
    }
    app.save(&egui::Context::default(), None);
    assert!(app.unsaved().is_empty());
    app.faults.clear();
    app.load_faults_from(&dir.join("Side A-faults.txt"));
    assert_eq!(toast_text(&app), "1 fault loaded");
    assert_eq!(app.faults.len(), 1);
    assert!(app.problem.is_none() && app.unsaved().is_empty());
    // Marks of another list are not yet in the one beside the side.
    std::fs::write(dir.join("other.txt"), faults::list_text(&[faults::Fault::manual(30.0, 31.0)])).unwrap();
    app.load_faults_from(&dir.join("other.txt"));
    assert_eq!(app.unsaved(), ["faults"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn repair_works_with_no_fault_one_and_faults_at_the_ends() {
    let w = drawn(repair_app(&[]), [960.0, 600.0]);
    button(&w, "Mark at playhead");
    button(&w, "Find skips");
    assert!(w.query_by_label("Remove mark").is_none());
    let end = demo_app().duration();
    for spans in [vec![(20.0, 21.0)], vec![(0.0, 0.5), (end - 0.5, end)]] {
        for i in 0..spans.len() {
            let mut app = repair_app(&spans);
            app.selected_fault = Some(i);
            let mut w = drawn(app, [1440.0, 900.0]);
            for name in ["Recorded", "Repaired", "Close-up"] {
                button(&w, name).click();
                w.run_steps(3);
            }
            button(&w, "Remove mark").click();
            w.run_steps(3);
            assert_eq!(w.state().faults.len(), spans.len() - 1);
        }
    }
}

#[test]
fn many_faults_scroll_in_their_list() {
    let spans: Vec<(f64, f64)> = (0..200).map(|i| (f64::from(i) * 0.7 + 4.0, f64::from(i) * 0.7 + 4.2)).collect();
    for size in [[1440.0, 900.0], [960.0, 600.0], [640.0, 400.0]] {
        let mut w = drawn(repair_app(&spans), size);
        let find = button(&w, "Find skips").rect();
        assert!(find.bottom() <= size[1] - 36.0, "{size:?}: {find:?}");
        // Selected in the waveform: its row comes into view.
        w.state_mut().select_fault(Some(199), false);
        w.run_steps(20);
        let row = w.get_by_label_contains("200 Fault").rect();
        assert!(row.top() >= 44.0 + 32.0 && row.bottom() <= find.top(), "{size:?}: {row:?}");
    }
    // At 900 the whole panel is in view.
    let mut app = repair_app(&spans);
    app.selected_fault = Some(0);
    let w = drawn(app, [1440.0, 900.0]);
    assert!(button(&w, "Find skips").rect().bottom() <= 900.0 - 36.0);
}

#[test]
fn every_control_of_repair_is_reachable_in_the_smallest_window() {
    for size in [[960.0, 600.0], [640.0, 400.0]] {
        let mut app = damaged_app();
        app.selected_fault = Some(0);
        let mut w = drawn(app, size);
        let find = button(&w, "Find skips").rect();
        assert!(find.bottom() <= size[1] - 36.0 && find.bottom() > size[1] - 36.0 - 30.0, "{size:?}: {find:?}");
        assert!(button(&w, "Mark at playhead").rect().bottom() <= find.top());
        scroll_panel(&mut w, -3000.0);
        let last = button(&w, "Remove mark").rect();
        assert!(last.bottom() <= find.top() && last.top() >= 44.0 + 32.0, "{size:?}: {last:?}");
    }
}

// ------------------------------------------------------------------ gestures that change nothing

/// Where on the rail of the slider `name` the share `at` of its travel is, as a share of
/// its width: the travel ends a handle's radius inside the rail.
fn travel(w: &Side, name: &str, at: f32) -> f32 {
    let width = w.get_by_label(name).rect().width();
    (7.0 + at * (width - 14.0)) / width
}

/// The demo side with the panel of the slider `name`, and where its default lies.
fn at_default(name: &str) -> (Side, f32) {
    let mut app = repair_app(&[(20.0, 21.0)]);
    app.selected_fault = Some(0);
    let (tool, share) = match name {
        "Crossfade" => (Tool::Repair, (10.0f32 / 200.0).sqrt()),
        _ => (Tool::Split, 25.0 / 70.0),
    };
    app.tool = Some(tool);
    let w = drawn(app, [1440.0, 900.0]);
    let at = travel(&w, name, share);
    (w, at)
}

fn value_of(w: &Side, name: &str) -> f32 {
    match name {
        "Crossfade" => w.state().faults[0].xfade_ms,
        _ => w.state().settings.sensitivity,
    }
}

#[test]
fn a_drag_away_and_back_leaves_no_step() {
    for name in ["Sensitivity", "Crossfade"] {
        let (mut w, home) = at_default(name);
        let default = value_of(&w, name);
        slide(&mut w, name, &[home, 0.8, home]);
        assert_eq!(value_of(&w, name), default, "{name}");
        assert!(!w.state().history.can_undo(), "{name}");
        // A real drag, one that changes nothing, and a real one: two steps.
        slide(&mut w, name, &[home, 0.6]);
        let first = value_of(&w, name);
        assert_ne!(first, default, "{name}");
        let there = w.get_by_label(name).rect().width();
        let back = (7.0 + share_of(name, first) * (there - 14.0)) / there;
        slide(&mut w, name, &[back, 0.9, back]);
        assert_eq!(value_of(&w, name), first, "{name}");
        slide(&mut w, name, &[back, 0.9]);
        w.state_mut().undo();
        assert_eq!(value_of(&w, name), first, "{name}");
        w.state_mut().undo();
        assert_eq!(value_of(&w, name), default, "{name}");
        assert!(!w.state().history.can_undo(), "{name}");
    }
}

/// The share of its travel where the slider `name` shows `value`.
fn share_of(name: &str, value: f32) -> f32 {
    match name {
        "Crossfade" => (value / 200.0).sqrt(),
        _ => (value * 100.0 - 5.0) / 70.0,
    }
}

#[test]
fn a_double_click_at_the_default_leaves_no_step() {
    for name in ["Sensitivity", "Crossfade"] {
        let mut app = repair_app(&[(20.0, 21.0)]);
        app.selected_fault = Some(0);
        app.tool = Some(if name == "Crossfade" { Tool::Repair } else { Tool::Split });
        app.spectro_mix = 0.0;
        // Short frames, so that two clicks in a row are a double-click.
        let mut w = Harness::builder()
            .with_size([1440.0, 900.0])
            .with_step_dt(0.05)
            .with_accessibility_check(false)
            .with_context_setup(crate::ui::theme::apply)
            .build_ui_state(|ui, app: &mut SlicerApp| app.draw(ui), app);
        w.run_steps(4);
        let default = value_of(&w, name);
        let r = w.get_by_label(name).rect();
        let at = egui::pos2(r.left() + 0.8 * r.width(), r.center().y);
        for _ in 0..2 {
            w.drag_at(at);
            w.drop_at(at);
        }
        w.run_steps(20);
        assert_eq!(value_of(&w, name), default, "{name}");
        assert!(!w.state().history.can_undo(), "{name}");
    }
}

#[test]
fn a_gesture_after_a_dropped_one_is_a_step_of_its_own() {
    let (mut w, home) = at_default("Sensitivity");
    let r = w.get_by_label("Sensitivity").rect();
    let at = |s: f32| egui::pos2(r.left() + s * r.width(), r.center().y);
    // The panel closes under the pointer: the slider never says that the drag ended.
    w.drag_at(at(home));
    w.run_steps(2);
    w.hover_at(at(0.6));
    w.run_steps(2);
    w.state_mut().tool = None;
    w.run_steps(2);
    w.drop_at(at(0.6));
    w.run_steps(2);
    let first = w.state().settings.sensitivity;
    w.state_mut().tool = Some(Tool::Split);
    w.run_steps(3);
    slide(&mut w, "Sensitivity", &[0.6, 0.9]);
    assert_ne!(w.state().settings.sensitivity, first);
    w.state_mut().undo();
    assert_eq!(w.state().settings.sensitivity, first);
    w.state_mut().undo();
    assert_eq!(w.state().settings.sensitivity, 0.30);
}

// ------------------------------------------------------------------ the Titles panel

fn has_field(w: &Side, name: &str) -> bool {
    w.query_by_role_and_label(egui::accesskit::Role::TextInput, name).is_some()
}

fn field<'a>(w: &'a Side, name: &'a str) -> egui_kittest::Node<'a> {
    w.get_by_role_and_label(egui::accesskit::Role::TextInput, name)
}

/// The release of the fixtures: side A and side B with six tracks each.
fn fixture_release() -> crate::discogs::Release {
    let json = serde_json::from_str(include_str!("../../tests/fixtures/discogs-release-9576714.json")).unwrap();
    crate::discogs::Release { json, artists: Default::default() }
}

/// The demo side with Titles open and side A of the fixture release chosen.
fn released_app() -> SlicerApp {
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    app.set_release(fixture_release());
    app.choose_release_side("A".into());
    app.apply_discogs_titles();
    app.history.reset(app.doc());
    app
}

#[test]
fn a_different_track_count_is_a_problem() {
    let mut w = drawn(released_app(), [1440.0, 900.0]);
    assert!(w.query_by_label("Release lists 6 tracks, found 5").is_some());
    assert!(w.query_by_label(NOTE).is_none());
    button(&w, "Split into 6").click();
    w.run_steps(3);
    assert_eq!(w.state().settings.track_count, 6);
}

#[test]
fn own_tags_stay_open_after_a_restart() {
    let dir = settings_folder("own-tags");
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    app.restore_window();
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(!has_field(&w, "Encoded by"), "starts closed");
    button(&w, "Your own tags").click();
    w.run_steps(3);
    assert!(has_field(&w, "Encoded by") && has_field(&w, "Rating"));
    assert!(Window::load().open_folds.contains("own-tags"));
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    app.restore_window();
    let w = drawn(app, [1440.0, 900.0]);
    assert!(has_field(&w, "Encoded by"), "open after the restart");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn file_info_shows_the_levels() {
    let mut app = demo_app();
    app.tool = Some(Tool::Info);
    let w = drawn(app, [1440.0, 900.0]);
    let an = w.state().analysis.as_ref().unwrap();
    for (name, db) in [("Groove noise", an.floor_db), ("Music", an.music_db), ("Threshold", w.state().threshold_db)] {
        assert!(w.query_by_label(name).is_some(), "{name}");
        assert!(db < 0.0);
        let shown = format!("\u{2212}{:.0} dB", -db);
        assert!(w.query_all_by_label(&shown).next().is_some(), "{name}: {shown}");
    }
    for name in ["Format", "Folder", "Titles from", "Levels"] {
        assert!(w.query_by_label(name).is_some(), "{name}");
    }
}

const RELEASE_FIELD: &str = "Release link";

/// Titles open, with `text` in the Release field.
fn titles_app(text: &str) -> SlicerApp {
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    app.discogs_ref = text.into();
    app
}

/// A release on its way, which the test answers itself.
fn release_job(app: &mut SlicerApp) -> super::DiscogsSlot {
    let slot = super::DiscogsSlot::default();
    app.discogs_job = Some(slot.clone());
    slot
}

#[test]
fn enter_in_the_release_field_loads_it() {
    let mut w = drawn(titles_app(""), [1440.0, 900.0]);
    assert!(disabled(&w, "Load release"));
    button(&w, "Load release").hover();
    w.run_steps(30);
    assert!(w.query_by_label("Enter a release link first").is_some());
    field(&w, RELEASE_FIELD).click();
    w.run_steps(3);
    w.event(egui::Event::Text("r123".into()));
    w.run_steps(3);
    w.key_press(egui::Key::Enter);
    w.run_steps(4);
    assert_eq!(w.state().release_jobs, [123]);
    // The test window never goes on the network: its answer is that there is none.
    for _ in 0..200 {
        if w.state().discogs_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        w.run_steps(1);
    }
    assert_eq!(w.state().problem.as_ref().unwrap().what, "Can't reach Discogs");
}

#[test]
fn a_release_still_loading_can_be_canceled() {
    let mut app = titles_app("123");
    let slot = release_job(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("Load release").is_none(), "progress in its place");
    assert!(w.query_by_role_and_label(egui::accesskit::Role::ProgressIndicator, "Loading release").is_some());
    assert!(!disabled(&w, "Play") && !disabled(&w, "Split"));
    // Another one cannot be started meanwhile.
    w.state_mut().start_discogs();
    assert!(w.state().release_jobs.is_empty());
    button(&w, "Cancel").click();
    w.run_steps(3);
    assert!(w.state().discogs_job.is_none() && !disabled(&w, "Load release"));
    *slot.lock().unwrap() = Some(Ok(fixture_release()));
    w.run_steps(3);
    assert!(w.state().discogs.is_none() && !w.state().history.can_undo(), "the late answer changes nothing");
}

#[test]
fn only_the_newest_release_job_counts() {
    let mut app = titles_app("123");
    let old = release_job(&mut app);
    app.discogs_job = None;
    let new = release_job(&mut app);
    *old.lock().unwrap() = Some(Err(crate::discogs::Failure::NotFound));
    app.poll_jobs();
    assert!(app.problem.is_none() && app.discogs_job.is_some());
    *new.lock().unwrap() = Some(Ok(fixture_release()));
    app.poll_jobs();
    assert!(app.discogs.is_some() && app.discogs_job.is_none());
}

#[test]
fn another_side_and_remove_release_cancel_loading() {
    let mut app = titles_app("123");
    let slot = release_job(&mut app);
    open_demo_again(&mut app);
    assert!(app.discogs_job.is_none());
    *slot.lock().unwrap() = Some(Ok(fixture_release()));
    app.poll_jobs();
    assert!(app.discogs.is_none());

    let slot = release_job(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Remove release").click();
    w.run_steps(3);
    assert!(w.state().discogs_job.is_none());
    *slot.lock().unwrap() = Some(Ok(fixture_release()));
    w.run_steps(3);
    assert!(w.state().discogs.is_none());
    assert!(disabled(&w, "Remove release"), "nothing to remove");
}

#[test]
fn a_release_that_cannot_be_loaded_says_what_to_do() {
    use crate::discogs::Failure;
    for (failure, what, fix) in [
        (Failure::NotFound, "Release not found", "Check the number or address, then load again."),
        (Failure::TooMany, "Discogs asks to wait", "Try again in a minute."),
        (Failure::Refused(401), "Discogs refused the token", "Enter a new token in Settings."),
        (Failure::Unreachable("Discogs: no route".into()), "Can't reach Discogs", "Check the network, then load again."),
        (Failure::Other("Discogs: http status: 500".into()), "Can't load the release", "Try again later."),
    ] {
        let mut app = titles_app("123");
        *release_job(&mut app).lock().unwrap() = Some(Err(failure.clone()));
        let w = drawn(app, [1440.0, 900.0]);
        let p = w.state().problem.as_ref().unwrap();
        assert_eq!((p.what.as_str(), p.fix.as_str()), (what, fix));
        assert!(w.query_by_label(what).is_some() && w.query_by_label(fix).is_some());
        assert!(!disabled(&w, "Load release"));
    }
    // What is no release is not asked for.
    let mut app = titles_app("my favourite record");
    app.start_discogs();
    assert!(app.release_jobs.is_empty() && app.discogs_job.is_none());
    assert_eq!(app.problem.as_ref().unwrap().what, "That is no Discogs release");
    app.discogs_ref = "123".into();
    app.start_discogs();
    assert!(app.problem.is_none(), "the next try ends it");
}

#[test]
fn one_release_is_one_step_and_typed_titles_come_back() {
    let mut app = titles_app("9576714");
    app.history.reset(app.doc());
    let slot = release_job(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    // A title is being typed when the answer comes.
    field(&w, "Title of track 1").click();
    w.run_steps(3);
    w.event(egui::Event::Text(" by hand".into()));
    w.run_steps(3);
    let typed = w.state().titles[0].clone();
    assert!(typed.contains("by hand"), "{typed}");
    *slot.lock().unwrap() = Some(Ok(fixture_release()));
    w.run_steps(3);
    let release = w.state().release_titles();
    assert_eq!(w.state().titles[..5], release[..5]);
    assert_eq!(w.state().album, w.state().discogs.as_ref().unwrap().album);
    assert_eq!(w.state().settings.track_count, 0, "loading does not split");
    w.state_mut().undo();
    assert_eq!(w.state().titles[0], typed);
    w.state_mut().undo();
    assert_eq!(w.state().titles[0], "Track 01");
    assert!(!w.state().history.can_undo());
}

#[test]
fn split_into_asks_before_replacing_hand_set_cuts() {
    let mut app = released_app();
    split_third(&mut app);
    // Seven tracks now, the release lists six.
    split_third(&mut app);
    assert_eq!(app.cuts.len() + 1, 7);
    app.titles[0] = "Mine".into();
    app.record("Title of track 01 changed");
    let before = (app.slices(), app.titles.clone());
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("Release lists 6 tracks, found 7").is_some());
    assert!(w.query_by_label(NOTE).is_some());
    button(&w, "Split into 6").click();
    w.run_steps(3);
    assert!(!w.state().edited && w.state().settings.track_count == 6);
    w.state_mut().undo();
    w.run_steps(3);
    assert_eq!((w.state().slices(), w.state().titles.clone()), before);
    assert_eq!(w.state().settings.track_count, 0);
}

#[test]
fn split_into_rests_when_the_pauses_are_not_there() {
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    app.set_release(super::titles::demo_release(&[40]));
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Split into 40").click();
    w.run_steps(3);
    assert!(disabled(&w, "Split into 40"), "nothing more to find");
}

#[test]
fn the_side_is_chosen_with_segments_or_a_list() {
    // Two sides: segments, with "All" for a file that holds both.
    let mut w = drawn(released_app(), [1440.0, 900.0]);
    button(&w, "B").click();
    w.run_steps(3);
    assert_eq!(chosen(w.state()).as_deref(), Some("B"));
    assert_eq!(w.state().titles[..5], w.state().release_titles()[..5]);
    button(&w, "All").click();
    w.run_steps(3);
    assert_eq!(chosen(w.state()).as_deref(), Some("*"));
    assert!(w.query_by_label("Release lists 12 tracks, found 5").is_some());
    let both = w.state().titles.clone();
    w.state_mut().undo();
    assert_ne!(w.state().titles, both, "a side change is a step");
    assert_eq!(chosen(w.state()).as_deref(), Some("B"), "titles and side stay in step");
    // Five sides: a list.
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    app.set_release(super::titles::demo_release(&[5, 4, 3, 2, 1]));
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("All").is_none());
    w.get_by_label("Sides in file: All, 15 tracks").click();
    w.run_steps(3);
    w.get_by_label("C, 3 tracks").click();
    w.run_steps(3);
    assert_eq!(chosen(w.state()).as_deref(), Some("C"));
    assert_eq!(w.state().titles[0], w.state().release_titles()[0]);
}

#[test]
fn removing_the_release_keeps_titles_and_album() {
    let mut w = drawn(released_app(), [1440.0, 900.0]);
    let kept = (w.state().titles.clone(), w.state().album.clone());
    button(&w, "Remove release").click();
    w.run_steps(3);
    assert!(w.state().discogs.is_none());
    assert_eq!((w.state().titles.clone(), w.state().album.clone()), kept);
}

#[test]
fn names_are_read_from_the_file_beside() {
    let dir = settings_folder("names-beside");
    let mut app = app_with_file(&dir);
    app.tool = Some(Tool::Titles);
    app.history.reset(app.doc());
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(disabled(&w, "Read from file"));
    button(&w, "Read from file").hover();
    w.run_steps(30);
    assert!(w.query_by_label("No Side A-tracks.txt beside the recording").is_some());
    std::fs::write(dir.join("Side A-tracks.txt"), "First\nSecond\n").unwrap();
    w.hover_at(egui::pos2(10.0, 300.0));
    w.run_steps(30);
    assert!(disabled(&w, "Read from file"), "not looked for on every frame");
    w.event(egui::Event::WindowFocused(true));
    w.run_steps(3);
    button(&w, "Read from file").hover();
    w.run_steps(30);
    assert!(w.query_by_label("Read Side A-tracks.txt").is_some(), "the name, not the path");
    button(&w, "Read from file").click();
    w.run_steps(3);
    assert_eq!(w.state().titles[..2], ["First", "Second"]);
    w.state_mut().undo();
    assert_eq!(w.state().titles[0], "Track 01");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_demo_side_has_no_names_file() {
    let w = drawn(titles_app(""), [1440.0, 900.0]);
    assert!(disabled(&w, "Read from file"));
}

#[test]
fn file_info_says_where_the_titles_are_from() {
    let mut app = demo_app();
    app.tool = Some(Tool::Info);
    let mut w = drawn(app, [1440.0, 900.0]);
    let shows = |w: &Side, text: &str| w.query_by_label(text).is_some();
    assert!(shows(&w, "Not named"));
    w.state_mut().titles[0] = "Mine".into();
    w.run_steps(3);
    assert!(shows(&w, "Typed by hand"));
    w.state_mut().set_release(fixture_release());
    w.run_steps(3);
    assert!(shows(&w, "Discogs"));
    w.state_mut().names_read = vec!["Mine".into()];
    w.state_mut().titles[0] = "Mine".into();
    w.run_steps(3);
    assert!(shows(&w, "Names file"));
}

#[test]
fn file_info_shows_the_folder_and_not_its_path() {
    let dir = settings_folder("folder");
    let mut app = app_with_file(&dir);
    app.tool = Some(Tool::Info);
    let mut w = drawn(app, [1440.0, 900.0]);
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    let full = dir.display().to_string();
    assert!(w.query_by_label(&full).is_none());
    w.get_by_label(&name).hover();
    w.run_steps(30);
    assert!(w.query_by_label(&full).is_some(), "the path is the tooltip");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn long_names_stay_in_the_panel() {
    let long = "An Extremely Long Title That Goes On ".repeat(4)[..120].to_string();
    let mut release = super::titles::demo_release(&[5]);
    release.json["title"] = long.clone().into();
    release.json["artists"][0]["name"] = long.clone().into();
    release.json["labels"][0]["name"] = long.clone().into();
    release.json["tracklist"][0]["title"] = long.clone().into();
    for size in [[960.0, 600.0], [640.0, 400.0]] {
        let mut app = demo_app();
        app.tool = Some(Tool::Titles);
        app.set_release(release.clone());
        let w = drawn(app, size);
        let album = field(&w, "Artist - Album").rect();
        assert!(album.left() >= size[0] - 48.0 - 280.0 && album.right() <= size[0] - 48.0, "{size:?}: {album:?}");
        // The two lines of the release, in the panel; the table has the long title too.
        let left = size[0] - 328.0;
        let lines: Vec<_> = w.query_all_by_label_contains("An Extremely Long").map(|n| n.rect()).filter(|r| r.left() >= left).collect();
        assert!(lines.len() >= 2, "{size:?}: {lines:?}");
        for line in lines {
            assert!(line.right() <= size[0] - 48.0, "{size:?}: {line:?}");
        }
    }
}

#[test]
fn load_release_is_pinned_in_a_low_window() {
    for size in [[960.0, 600.0], [640.0, 400.0]] {
        let mut w = drawn(released_app(), size);
        let at = button(&w, "Load release").rect();
        assert!(at.bottom() <= size[1] - 36.0 && at.bottom() > size[1] - 36.0 - 30.0, "{size:?}: {at:?}");
        scroll_panel(&mut w, -3000.0);
        assert_eq!(button(&w, "Load release").rect(), at, "it stays");
        let fold = button(&w, "Your own tags").rect();
        assert!(fold.bottom() <= at.top(), "{size:?}: {fold:?} / {at:?}");
    }
}

#[test]
fn the_export_dialog_keeps_what_a_release_adds() {
    let mut app = released_app();
    app.dialog = Some(Dialog::Export);
    let w = drawn(app, [1440.0, 900.0]);
    for name in ["Discogs tags and names", "Album folder"] {
        assert!(w.query_by_label(name).is_some(), "{name}");
    }
}

// ------------------------------------------------------------------ a release and the next side

const NOT_USED: &str = "Release not used yet";

/// The demo side opened as the file `path`.
fn open_side(app: &mut SlicerApp, path: &std::path::Path) {
    app.set_loaded(demo_side_at(path));
}

/// The side of the release that the window uses.
fn chosen(app: &SlicerApp) -> Option<String> {
    app.discogs.as_ref().and_then(|d| d.side.clone())
}

/// A release with five tracks on side A and on side B, loaded for "Album Side A.wav".
fn side_a_of_a_release(dir: &std::path::Path) -> SlicerApp {
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    open_side(&mut app, &dir.join("Album Side A.wav"));
    app.set_release(super::titles::demo_release(&[5, 5]));
    assert_eq!(chosen(&app).as_deref(), Some("A"));
    app
}

/// Nothing of the release is in what the side is saved or exported as.
fn nothing_of_the_release(app: &SlicerApp, stem: &str) {
    assert_eq!(chosen(app), None);
    assert_eq!(app.album, stem);
    assert!(app.slice_tags("now").iter().all(Option::is_none), "no tags");
    for (i, slice) in app.titled_slices().iter().enumerate() {
        let name = crate::export::named_slice(i, slice, app.slice_tags("now")[i].as_ref(), "flac");
        assert!(!name.contains("Nora Vale"), "{name}");
    }
    assert_eq!(app.tool_dot(Tool::Titles), Some(Dot::Bad));
}

#[test]
fn the_next_side_of_the_same_name_takes_its_titles() {
    let dir = settings_folder("next-side");
    let mut app = side_a_of_a_release(&dir);
    let side_a = app.titles.clone();
    open_side(&mut app, &dir.join("Album Side B.wav"));
    assert_eq!(chosen(&app).as_deref(), Some("B"));
    assert_eq!(toast_text(&app), "Titles from side B");
    let side_b = app.titles.clone();
    assert_eq!(side_b, app.release_titles());
    assert!(side_b != side_a && app.album.starts_with("Nora Vale"));
    let tags = app.slice_tags("now");
    assert_eq!(crate::discogs::tag(tags[0].as_ref().unwrap(), "TRACKNUMBER").unwrap(), &["06"]);
    let name = crate::export::named_slice(0, &app.titled_slices()[0], tags[0].as_ref(), "flac");
    assert!(name.contains("Nora Vale") && name.contains(&side_b[0]), "{name}");
    app.undo();
    nothing_of_the_release(&app, "Album Side B");
    assert_eq!(app.titles[0], "Track 01");
    assert!(!app.history.can_undo(), "one step");
    app.redo();
    assert_eq!((chosen(&app).as_deref(), &app.titles), (Some("B"), &side_b));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_release_follows_to_the_file_with_the_next_two_sides() {
    let dir = settings_folder("next-pair");
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    open_side(&mut app, &dir.join("Album Side A+B.wav"));
    app.set_release(super::titles::demo_release(&[2, 3, 2, 3]));
    assert_eq!((chosen(&app).as_deref(), app.discogs_side_count()), (Some("A+B"), Some(5)));
    open_side(&mut app, &dir.join("Album Side C+D.wav"));
    assert_eq!((chosen(&app).as_deref(), app.discogs_side_count()), (Some("C+D"), Some(5)));
    assert_eq!(toast_text(&app), "Titles from sides C+D");
    assert_eq!(app.titles, app.release_titles());
    let tags = app.slice_tags("now");
    assert_eq!(crate::discogs::tag(tags[0].as_ref().unwrap(), "TRACKNUMBER").unwrap(), &["06"]);
}

#[test]
fn the_two_sides_of_a_record_can_be_picked() {
    let mut app = titles_app("");
    app.set_release(super::titles::demo_release(&[2, 3, 2, 3]));
    let mut w = drawn(app, [1440.0, 900.0]);
    w.get_by_label("Sides in file: All, 10 tracks").click();
    w.run_steps(3);
    assert!(w.query_by_label("A+B, 5 tracks").is_some());
    w.get_by_label("C+D, 5 tracks").click();
    w.run_steps(3);
    assert_eq!(chosen(w.state()).as_deref(), Some("C+D"));
    assert_eq!(w.state().titles, w.state().release_titles());
    // Both sides of a single record are all of it.
    let mut app = titles_app("");
    app.set_release(super::titles::demo_release(&[5, 5]));
    let w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("All").is_some() && w.query_by_label("A+B").is_none());
}

#[test]
fn a_release_is_not_used_for_an_unrelated_side() {
    let dir = settings_folder("unrelated");
    for name in ["Other Side B.wav", "Album Side C.wav", "Elsewhere/Album Side B.wav", "Album.wav"] {
        let mut app = side_a_of_a_release(&dir);
        open_side(&mut app, &dir.join(name));
        let stem = std::path::Path::new(name).file_stem().unwrap().to_str().unwrap();
        nothing_of_the_release(&app, stem);
        assert_eq!(app.titles[0], "Track 01", "{name}");
        assert!(!app.history.can_undo(), "{name}");
        // Splitting again brings nothing in either.
        app.redetect("Split again");
        nothing_of_the_release(&app, stem);
        // Nor does the sibling of a side that did not use it.
        open_side(&mut app, &dir.join("Other Side A.wav"));
        nothing_of_the_release(&app, "Other Side A");
    }
    let mut app = side_a_of_a_release(&dir);
    open_side(&mut app, &dir.join("Album.wav"));
    // The cut list names the file, not the release.
    app.save(&egui::Context::default(), None);
    let cue = std::fs::read_to_string(dir.join("Album.cue")).unwrap();
    assert!(!cue.contains("Nora Vale") && !cue.contains("Lantern"), "{cue}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_side_is_picked_for_a_file_that_names_none() {
    let dir = settings_folder("pick");
    let mut app = side_a_of_a_release(&dir);
    open_side(&mut app, &dir.join("Album.wav"));
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Titles, release not used");
    assert!(w.query_by_label(NOT_USED).is_some() && w.query_by_label("Choose the sides in this file.").is_some());
    assert!(w.query_by_label_contains("Release lists").is_none());
    button(&w, "B").click();
    w.run_steps(3);
    assert_eq!(chosen(w.state()).as_deref(), Some("B"));
    assert!(w.query_by_label(NOT_USED).is_none());
    let picked = w.state().titles.clone();
    assert_eq!(picked, w.state().release_titles());
    let tags = w.state().slice_tags("now");
    let name = crate::export::named_slice(0, &w.state().titled_slices()[0], tags[0].as_ref(), "flac");
    assert!(name.contains("Nora Vale") && name.contains(&picked[0]), "{name}");
    w.state_mut().undo();
    nothing_of_the_release(w.state(), "Album");
    assert!(!w.state().history.can_undo());
    w.state_mut().redo();
    assert_eq!(chosen(w.state()).as_deref(), Some("B"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_release_of_one_unnamed_side_can_still_be_picked() {
    let dir = settings_folder("one-side");
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    let mut release = super::titles::demo_release(&[5]);
    for t in release.json["tracklist"].as_array_mut().unwrap() {
        t["position"] = "".into();
    }
    app.set_release(release);
    open_side(&mut app, &dir.join("Album.wav"));
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "All").click();
    w.run_steps(3);
    assert_eq!(w.state().titles, w.state().release_titles());
    assert!(w.query_by_label(NOT_USED).is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_names_file_wins_on_the_next_side() {
    let dir = settings_folder("names-win");
    let mut app = side_a_of_a_release(&dir);
    std::fs::write(dir.join("Album Side B-tracks.txt"), "First\nSecond\n").unwrap();
    open_side(&mut app, &dir.join("Album Side B.wav"));
    assert_eq!(chosen(&app).as_deref(), Some("B"));
    assert_eq!(app.titles[..2], ["First", "Second"]);
    assert_eq!(app.titles[2..], app.release_titles()[2..]);
    std::fs::write(dir.join("Album-tracks.txt"), "Third\n").unwrap();
    open_side(&mut app, &dir.join("Album.wav"));
    nothing_of_the_release(&app, "Album");
    assert_eq!(app.titles[0], "Third");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_removed_or_replaced_release_leaves_the_history_in_step() {
    let mut app = titles_app("");
    app.set_release(fixture_release());
    app.remove_release();
    app.record("Nothing changed");
    app.undo();
    assert_eq!(toast_text(&app), "Undone: Titles from Discogs", "no empty step after removing");
    let mut app = titles_app("");
    app.set_release(super::titles::demo_release(&[5]));
    app.set_release(fixture_release());
    app.undo();
    assert_eq!(chosen(&app), None, "the titles before are not from this release");
    app.redo();
    assert!(chosen(&app).is_some());
}

#[test]
fn a_side_that_arrives_drops_the_release_on_its_way() {
    let mut app = released_app();
    let slot = release_job(&mut app);
    app.start_loading(std::path::PathBuf::from("no such side.wav"));
    assert!(app.discogs_job.is_some(), "not before there is another side");
    open_demo_again(&mut app);
    app.loading = None;
    assert!(app.discogs_job.is_none());
    let before = (chosen(&app), app.titles.clone(), app.album.clone());
    *slot.lock().unwrap() = Some(Ok(super::titles::demo_release(&[5])));
    app.poll_jobs();
    assert_eq!((chosen(&app), app.titles.clone(), app.album.clone()), before);
}

#[test]
fn own_tags_say_why_they_cannot_be_typed() {
    for (released, tagging, why) in [(false, true, "Load a release first"), (true, false, "Turn on Discogs tags in Export")] {
        let mut app = if released { released_app() } else { titles_app("") };
        app.discogs_tag = tagging;
        app.tag_opts.encoded_by = "Kept".into();
        app.open_folds.insert("own-tags".into());
        let mut w = drawn(app, [1440.0, 900.0]);
        for name in ["Encoded by", "Rating"] {
            assert!(field(&w, name).accesskit_node().is_disabled(), "{name}: {why}");
        }
        field(&w, "Encoded by").hover();
        w.run_steps(30);
        assert!(w.query_by_label(why).is_some(), "{why}");
        assert_eq!(w.state().tag_opts.encoded_by, "Kept");
    }
    let mut app = released_app();
    app.open_folds.insert("own-tags".into());
    let w = drawn(app, [1440.0, 900.0]);
    assert!(!field(&w, "Encoded by").accesskit_node().is_disabled());
    let mut app = released_app();
    app.discogs.as_mut().unwrap().side = None;
    app.open_folds.insert("own-tags".into());
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(field(&w, "Rating").accesskit_node().is_disabled());
    field(&w, "Rating").hover();
    w.run_steps(30);
    assert!(w.query_by_label("Choose the sides in this file first").is_some());
}

#[test]
fn more_than_four_choices_are_a_list() {
    for (sides, list) in [(&[3, 3][..], false), (&[3, 3, 3][..], true)] {
        let mut app = titles_app("");
        app.set_release(super::titles::demo_release(sides));
        let w = drawn(app, [1440.0, 900.0]);
        assert_eq!(w.query_by_label_contains("Sides in file: ").is_some(), list, "{sides:?}");
        assert_eq!(w.query_by_label("All").is_some(), !list, "{sides:?}");
    }
}

#[test]
fn removing_the_release_does_not_look_like_closing_the_panel() {
    let w = drawn(released_app(), [1440.0, 900.0]);
    let at = w.get_by_label("Remove release").rect();
    let glyphs: Vec<String> = shapes(&w)
        .iter()
        .filter_map(|s| match s {
            egui::Shape::Text(t) if at.contains(t.galley.rect.translate(t.pos.to_vec2()).center()) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(glyphs, ["\u{E4A6}"], "a trash can");
}

/// A real press and release on the strip.
fn click_strip(w: &mut Side, name: &str) {
    let at = button(w, name).rect().center();
    press_release(w, at, egui::PointerButton::Primary);
    w.run_steps(4);
}

#[test]
fn what_is_being_typed_is_a_step_when_the_panel_goes() {
    let mut w = drawn(titles_app(""), [1440.0, 900.0]);
    field(&w, "Artist - Album").click();
    w.run_steps(3);
    w.event(egui::Event::Text(" live".into()));
    w.run_steps(3);
    click_strip(&mut w, "Split");
    assert_eq!(w.state().tool, Some(Tool::Split));
    let typed = w.state().album.clone();
    assert!(typed.contains("live"), "{typed}");
    w.state_mut().undo();
    assert_eq!(w.state().album, "Demo");
    // The panel closed by its own icon.
    w.state_mut().tool = Some(Tool::Titles);
    w.run_steps(3);
    field(&w, "Artist - Album").click();
    w.run_steps(3);
    w.event(egui::Event::Text(" again".into()));
    w.run_steps(3);
    click_strip(&mut w, "Titles");
    assert_eq!(w.state().tool, None);
    w.state_mut().undo();
    assert_eq!(w.state().album, "Demo");

    let mut app = repair_app(&[(20.0, 21.0)]);
    app.selected_fault = Some(0);
    let mut w = drawn(app, [1440.0, 900.0]);
    field(&w, "End").click();
    w.run_steps(3);
    w.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    w.event(egui::Event::Text("0:22".into()));
    w.run_steps(3);
    click_strip(&mut w, "Split");
    assert_eq!(w.state().faults[0].end, 22.0);
}

#[test]
fn one_track_is_not_one_tracks() {
    let mut app = titles_app("");
    app.set_release(super::titles::demo_release(&[1]));
    let w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("Release lists 1 track, found 5").is_some());
}

#[test]
fn a_title_beyond_the_list_counts_for_where_titles_are_from() {
    let mut app = demo_app();
    app.tool = Some(Tool::Info);
    app.set_release(super::titles::demo_release(&[3]));
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("Discogs").is_some());
    w.state_mut().titles[4] = "Mine".into();
    w.run_steps(3);
    assert!(w.query_by_label("Typed by hand").is_some());
    w.state_mut().discogs = None;
    w.state_mut().names_read = vec!["Mine".into()];
    w.state_mut().titles = ["Mine", "Track 02", "Track 03", "Track 04", "Mine"].map(String::from).to_vec();
    w.run_steps(3);
    assert!(w.query_by_label("Typed by hand").is_some(), "the fifth is not from the file");
    w.state_mut().titles[4] = "Track 05".into();
    w.run_steps(3);
    assert!(w.query_by_label("Names file").is_some());
}

#[test]
fn the_year_of_a_release_is_on_the_second_line() {
    let mut app = titles_app("");
    app.set_release(super::titles::demo_release(&[5]));
    let w = drawn(app, [960.0, 600.0]);
    assert!(w.query_by_label("Nora Vale Quartet – Harbour Lights").is_some());
    assert!(w.query_by_label("1974 · Example Sound EXS 001").is_some());
}

// ------------------------------------------------------------------ Save and leaving a side

/// A side opened from `dir`, as it was just loaded.
fn saving_app(dir: &std::path::Path) -> SlicerApp {
    let mut app = demo_app();
    open_side(&mut app, &dir.join("Side A.wav"));
    app.tool = Some(Tool::Split);
    app
}

/// A time inside the second track, far from its boundaries.
fn second_track_middle(app: &SlicerApp) -> f64 {
    let (s, e) = app.slices()[1];
    (s + e) / 2.0
}

fn cut_and_mark(app: &mut SlicerApp) {
    app.add_cut(second_track_middle(app));
    app.add_fault(20.0, 21.0);
}

fn read(dir: &std::path::Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The names of the files in `dir`, sorted.
fn files_in(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// A click on the button `name` of the open dialog, which is below the one of the top bar
/// that has the same name.
fn answer(w: &mut Side, name: &str) {
    let at = w
        .query_all_by_label(name)
        .map(|n| n.rect())
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .unwrap_or_else(|| panic!("no button {name}"))
        .center();
    press_release(w, at, egui::PointerButton::Primary);
    w.run_steps(3);
}

/// The person closes the window: what the program says to that.
fn request_close(w: &mut Side) -> Vec<egui::ViewportCommand> {
    let root = egui::ViewportId::ROOT;
    w.input_mut().viewports.get_mut(&root).unwrap().events.push(egui::ViewportEvent::Close);
    w.step();
    let commands = w.output().viewport_output[&root].commands.clone();
    w.input_mut().viewports.get_mut(&root).unwrap().events.clear();
    w.run_steps(3);
    commands
}

fn canceled(commands: &[egui::ViewportCommand]) -> bool {
    commands.contains(&egui::ViewportCommand::CancelClose)
}

/// The side that was asked to open: still loading, or already refused because there is no
/// such file.
fn loading(app: &SlicerApp) -> Option<&str> {
    let loading = app.loading.as_ref().map(|(name, _)| name.as_str());
    loading.or_else(|| app.problem.as_ref().and_then(|p| p.what.strip_prefix("Can't open ")))
}

#[test]
fn unsaved_names_what_changed() {
    let dir = settings_folder("unsaved");
    let mut app = saving_app(&dir);
    assert!(app.unsaved().is_empty(), "nothing after loading");
    app.add_cut(second_track_middle(&app));
    assert_eq!(app.unsaved(), ["tracks"]);
    app.add_fault(20.0, 21.0);
    assert_eq!(app.unsaved(), ["tracks", "faults"]);
    app.undo();
    app.undo();
    assert!(app.unsaved().is_empty(), "undone to what is on disk");

    app.titles[1] = "Ferry".into();
    assert_eq!(app.unsaved(), ["titles"]);
    app.titles[1] = "Track 02".into();
    app.album.push('x');
    assert_eq!(app.unsaved(), ["titles"]);
    app.album.pop();

    // Less than a sample is no change, a whole one is.
    let rate = f64::from(app.audio.as_ref().unwrap().rate);
    app.side_start += 0.2 / rate;
    assert!(app.unsaved().is_empty());
    app.side_start += 1.0 / rate;
    assert_eq!(app.unsaved(), ["tracks"]);
    app.side_start -= 1.2 / rate;
    assert!(app.unsaved().is_empty());

    // A setting counts through what it does to the tracks.
    app.settings.post_roll += 0.5;
    assert_eq!(app.unsaved(), ["tracks"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn opening_another_side_asks_first() {
    let dir = settings_folder("leave-open");
    let other = dir.join("Side B.wav");
    for choice in ["Cancel", "Don't save", "Save"] {
        let mut app = saving_app(&dir);
        cut_and_mark(&mut app);
        let cuts = app.cuts.len();
        let mut w = drawn(app, [1440.0, 900.0]);
        let ctx = w.ctx.clone();
        w.state_mut().leave(&ctx, Leave::Open(other.clone()));
        w.run_steps(3);
        assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Open(other.clone()))));
        assert!(w.query_by_label("Save changes to this recording?").is_some());
        assert_eq!(loading(w.state()), None, "nothing is loaded before the answer");
        answer(&mut w, choice);
        assert_eq!(w.state().dialog, None, "{choice}");
        assert_eq!(loading(w.state()), (choice != "Cancel").then_some("Side B.wav"), "{choice}");
        assert_eq!(w.state().cuts.len(), cuts, "the side stays until the next one is there");
        assert_eq!(dir.join("Side A.cue").exists(), choice == "Save", "{choice}");
        assert_eq!(dir.join("Side A-faults.txt").exists(), choice == "Save", "{choice}");
    }
    // Without changes nothing is asked.
    let mut app = saving_app(&dir);
    let ctx = egui::Context::default();
    app.leave(&ctx, Leave::Open(other.clone()));
    assert_eq!((app.dialog.clone(), loading(&app)), (None, Some("Side B.wav")));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn open_picks_the_file_after_the_question() {
    let dir = settings_folder("leave-pick");
    let mut app = saving_app(&dir);
    cut_and_mark(&mut app);
    app.pick_side = || Some(PathBuf::from("Picked.wav"));
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Open…").click();
    w.run_steps(3);
    assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Pick)));
    assert_eq!(loading(w.state()), None);
    answer(&mut w, "Don't save");
    assert_eq!(loading(w.state()), Some("Picked.wav"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn closing_asks_first() {
    let dir = settings_folder("leave-close");
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    assert!(!canceled(&request_close(&mut w)), "nothing to lose");
    assert_eq!(w.state().dialog, None);

    let mut app = saving_app(&dir);
    cut_and_mark(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(canceled(&request_close(&mut w)));
    assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Close)));
    assert!(canceled(&request_close(&mut w)), "a second one is canceled too");
    assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Close)));
    answer(&mut w, "Cancel");
    assert_eq!(w.state().dialog, None);
    assert!(canceled(&request_close(&mut w)), "Cancel allows nothing later");
    answer(&mut w, "Don't save");
    assert!(w.state().closing);
    assert!(!canceled(&request_close(&mut w)), "no second question");
    assert!(!dir.join("Side A.cue").exists());

    let mut app = saving_app(&dir);
    cut_and_mark(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    request_close(&mut w);
    answer(&mut w, "Save");
    assert!(w.state().closing && dir.join("Side A.cue").exists());
    assert!(!canceled(&request_close(&mut w)));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_failed_save_keeps_the_side_open() {
    let dir = settings_folder("leave-failed");
    let missing = dir.join("missing");
    let mut app = saving_app(&missing);
    cut_and_mark(&mut app);
    let before = app.unsaved();
    let mut w = drawn(app, [1440.0, 900.0]);
    request_close(&mut w);
    answer(&mut w, "Save");
    let app = w.state();
    assert!(!app.closing && app.dialog.is_none());
    assert_eq!(app.unsaved(), before);
    let p = app.problem.as_ref().unwrap();
    assert_eq!(p.what, "4 files not saved");
    for name in ["Side A.cue", "Side A.txt", "Side A-tracks.txt", "Side A-faults.txt"] {
        assert!(p.cause.contains(name), "{}", p.cause);
    }
    assert_eq!(p.fix, "Check that the folder of the recording can be written to, then save again.");
    assert!(!p.what.contains(&missing.display().to_string()));
    assert!(app.toast.as_ref().is_none_or(|t| !t.text.starts_with("Saved")), "a failed save is never a toast");
    assert!(canceled(&request_close(&mut w)), "still asked");
    let other = missing.join("Side B.wav");
    w.state_mut().dialog = None;
    let ctx = w.ctx.clone();
    w.state_mut().leave(&ctx, Leave::Open(other));
    w.run_steps(3);
    answer(&mut w, "Save");
    assert_eq!(loading(w.state()), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_partly_failed_save_counts_only_what_was_written() {
    let dir = settings_folder("partly");
    let mut app = saving_app(&dir);
    cut_and_mark(&mut app);
    // A folder where the CUE sheet should go.
    std::fs::create_dir(dir.join("Side A.cue")).unwrap();
    let ctx = egui::Context::default();
    app.save(&ctx, Some(Leave::Close));
    assert!(!app.closing);
    assert_eq!(app.problem.as_ref().unwrap().what, "Side A.cue not saved");
    assert_eq!(app.unsaved(), ["tracks"], "the faults were written, the cut list was not");
    assert_eq!(files_in(&dir), ["Side A-faults.txt", "Side A-tracks.txt", "Side A.cue", "Side A.txt"], "no temporary file stays");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_is_replaced_whole_or_not_at_all() {
    let dir = settings_folder("atomic");
    let path = dir.join("a.txt");
    crate::export::replace_file(&path, b"first").unwrap();
    crate::export::replace_file(&path, b"second").unwrap();
    assert_eq!(read(&dir, "a.txt"), "second");
    // Held by another program without letting anyone replace it.
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        assert!(crate::export::replace_file(&path, b"third").is_err());
        drop(held);
        assert_eq!(read(&dir, "a.txt"), "second");
    }
    assert_eq!(files_in(&dir), ["a.txt"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replacing_is_asked_once_per_file() {
    let dir = settings_folder("replace");
    std::fs::write(dir.join("Side A.cue"), "my own sheet").unwrap();
    let mut app = saving_app(&dir);
    app.save_faults_too = false;
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Save cut list").click();
    w.run_steps(3);
    assert!(w.query_by_label("Replace 1 file?").is_some());
    assert!(w.query_by_label("Side A.cue").is_some());
    answer(&mut w, "Cancel");
    assert_eq!(w.state().dialog, None);
    assert_eq!(files_in(&dir), ["Side A.cue"], "nothing is written before the answer");
    assert_eq!(read(&dir, "Side A.cue"), "my own sheet");

    button(&w, "Save cut list").click();
    w.run_steps(3);
    answer(&mut w, "Replace");
    assert_eq!(w.state().dialog, None);
    assert!(read(&dir, "Side A.cue").contains("TRACK 01 AUDIO"));
    assert_eq!(toast_text(w.state()), "Saved, 3 files");

    let at = second_track_middle(w.state());
    w.state_mut().add_cut(at);
    button(&w, "Save cut list").click();
    w.run_steps(3);
    assert_eq!(w.state().dialog, None, "the app wrote these");
    assert!(w.state().unsaved().is_empty());

    // Another program changed them since.
    std::fs::write(dir.join("Side A.cue"), "my own sheet").unwrap();
    std::fs::write(dir.join("Side A.txt"), "my own markers").unwrap();
    button(&w, "Save cut list").click();
    w.run_steps(3);
    assert!(w.query_by_label("Replace 2 files?").is_some());
    answer(&mut w, "Cancel");
    assert_eq!(read(&dir, "Side A.txt"), "my own markers");

    // Another side forgets what may be replaced, but a file with the same content needs no question.
    for name in files_in(&dir) {
        std::fs::remove_file(dir.join(name)).unwrap();
    }
    let mut app = saving_app(&dir);
    app.save_faults_too = false;
    app.sidecar = crate::export::SidecarChoice { cue: false, llc: true, markers: false };
    let ctx = egui::Context::default();
    app.save(&ctx, None);
    assert_eq!(app.dialog, None);
    open_side(&mut app, &dir.join("Side A.wav"));
    app.save(&ctx, None);
    assert_eq!(app.dialog, None, "the same content");
    app.add_cut(second_track_middle(&app));
    app.save(&ctx, None);
    assert_eq!(app.dialog, None, "written for this side since it opened");
    open_side(&mut app, &dir.join("Side A.wav"));
    app.save(&ctx, None);
    assert!(matches!(app.dialog, Some(Dialog::Replace { .. })), "a new start asks again: {:?}", app.dialog);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn files_read_for_the_side_are_replaced_only_when_nothing_of_them_gets_lost() {
    let dir = settings_folder("read-files");
    let ctx = egui::Context::default();
    let list = faults::list_text(&[faults::Fault::manual(20.0, 21.0)]);
    // A plain list of names and a fault list beside the side: read, so no question.
    std::fs::write(dir.join("Side A-tracks.txt"), "First\r\nSecond\r\n").unwrap();
    std::fs::write(dir.join("Side A-faults.txt"), &list).unwrap();
    let mut app = saving_app(&dir);
    assert!(app.unsaved().is_empty(), "what was read is saved");
    app.titles[0] = "Changed".into();
    app.delete_fault(0);
    app.save(&ctx, None);
    assert_eq!(app.dialog, None);
    assert!(read(&dir, "Side A-tracks.txt").starts_with("Changed\r\nSecond\r\n"));
    assert!(faults::parse_list(&read(&dir, "Side A-faults.txt")).unwrap().is_empty(), "the removed marks stay removed");
    std::fs::remove_file(dir.join("Side A.cue")).unwrap();
    std::fs::remove_file(dir.join("Side A.txt")).unwrap();

    // Comments, more names than tracks and a list that cannot be read are the person's.
    for names in ["First\t0:02\r\n", "a\r\nb\r\nc\r\nd\r\ne\r\nf\r\ng\r\n"] {
        std::fs::write(dir.join("Side A-tracks.txt"), names).unwrap();
        std::fs::write(dir.join("Side A-faults.txt"), "no list").unwrap();
        let mut app = saving_app(&dir);
        app.save(&ctx, None);
        let Some(Dialog::Replace { files, .. }) = &app.dialog else { panic!("{:?}", app.dialog) };
        assert_eq!(files, &["Side A-tracks.txt"], "without marks the unread list is left alone");
        app.add_fault(20.0, 21.0);
        app.save(&ctx, None);
        let Some(Dialog::Replace { files, .. }) = &app.dialog else { panic!("{:?}", app.dialog) };
        assert_eq!(files, &["Side A-tracks.txt", "Side A-faults.txt"]);
        assert_eq!(read(&dir, "Side A-tracks.txt"), names);
        assert_eq!(read(&dir, "Side A-faults.txt"), "no list");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_demo_side_never_asks() {
    let mut app = demo_app();
    cut_and_mark(&mut app);
    assert!(app.unsaved().is_empty());
    let mut w = drawn(app, [1440.0, 900.0]);
    for name in ["Save cut list", "Save options"] {
        assert!(disabled(&w, name), "{name}");
    }
    button(&w, "Save cut list").hover();
    w.run_steps(30);
    assert!(w.query_by_label("The demo recording can't be saved").is_some());
    assert!(!canceled(&request_close(&mut w)));
    let ctx = w.ctx.clone();
    w.state_mut().leave(&ctx, Leave::Demo);
    assert_eq!((w.state().dialog.clone(), loading(w.state())), (None, Some("Demo")));
}

#[test]
fn the_save_menu_picks_what_is_written() {
    let dir = settings_folder("menu");
    let mut app = saving_app(&dir);
    app.add_fault(20.0, 21.0);
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Save options").click();
    w.run_steps(3);
    for name in ["CUE sheet", "RX marker list", "LosslessCut project", "Fault list"] {
        assert!(w.query_by_label(name).is_some(), "{name}");
    }
    for name in ["CUE sheet", "RX marker list", "Fault list"] {
        w.get_by_label(name).click();
        w.run_steps(3);
    }
    assert!(disabled(&w, "Save cut list"), "no kind is chosen");
    assert!(!disabled(&w, "Save options"), "so that one can be");
    w.get_by_label("LosslessCut project").click();
    w.run_steps(3);
    assert!(!disabled(&w, "Save cut list"), "the menu stays open for more than one choice");
    w.key_press(egui::Key::Escape);
    w.run_steps(3);
    button(&w, "Save cut list").click();
    w.run_steps(3);
    assert_eq!(files_in(&dir), ["Side A-proj.llc", "Side A-tracks.txt"]);
    assert_eq!(toast_text(w.state()), "Saved, 2 files");
    assert_eq!(w.state().unsaved(), ["faults"]);
    // The choice stays for the next side.
    open_side(w.state_mut(), &dir.join("Side B.wav"));
    assert!(!w.state().sidecar.cue && w.state().sidecar.llc && !w.state().save_faults_too);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn leaving_after_save_stays_when_something_is_not_covered() {
    let dir = settings_folder("uncovered");
    let ctx = egui::Context::default();
    let mut app = saving_app(&dir);
    app.add_fault(20.0, 21.0);
    app.save_faults_too = false;
    app.save(&ctx, Some(Leave::Close));
    assert!(!app.closing);
    assert_eq!(app.unsaved(), ["faults"]);
    let p = app.problem.as_ref().unwrap();
    assert_eq!((p.what.as_str(), p.fix.as_str()), ("Not saved: faults", "Turn on Fault list in Save options, or don't save."));

    // Only a CUE sheet holds "Artist - Album".
    let mut app = saving_app(&dir);
    app.album = "A - B".into();
    app.sidecar = crate::export::SidecarChoice { cue: false, llc: true, markers: false };
    app.save(&ctx, Some(Leave::Close));
    assert!(!app.closing);
    assert_eq!(app.unsaved(), ["titles"]);
    assert_eq!(app.problem.as_ref().unwrap().fix, "Turn on CUE sheet in Save options, or don't save.");

    // Names alone do not hold the tracks.
    let mut app = saving_app(&dir);
    app.add_cut(second_track_middle(&app));
    app.sidecar = crate::export::SidecarChoice { cue: false, llc: false, markers: false };
    app.save(&ctx, Some(Leave::Close));
    assert!(!app.closing);
    assert_eq!(app.unsaved(), ["tracks"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn saving_an_unchanged_side_writes_the_lists() {
    let dir = settings_folder("first-save");
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    button(&w, "Save cut list").click();
    w.run_steps(3);
    assert_eq!(files_in(&dir), ["Side A-tracks.txt", "Side A.cue", "Side A.txt"], "no fault list without faults");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_footer_says_what_is_unsaved() {
    let dir = settings_folder("footer");
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    assert!(w.query_by_label("Not saved yet").is_some());
    cut_and_mark(w.state_mut());
    w.run_steps(3);
    assert!(w.query_by_label("Unsaved: tracks, faults").is_some());
    button(&w, "Save cut list").click();
    w.run_steps(3);
    assert!(w.query_by_label("Saved").is_some());
    w.state_mut().undo();
    w.run_steps(3);
    assert!(w.query_by_label("Unsaved: faults").is_some(), "undo is a change against the disk");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_dialog_keeps_the_focus_and_esc_cancels() {
    let dir = settings_folder("trap");
    let mut app = saving_app(&dir);
    cut_and_mark(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    request_close(&mut w);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..8 {
        w.key_press(egui::Key::Tab);
        w.run_steps(3);
        let focused: Vec<String> = w.query_all_by(|n| n.is_focused()).filter_map(|n| n.accesskit_node().label()).collect();
        assert_eq!(focused.len(), 1, "{focused:?}");
        seen.extend(focused);
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), ["Cancel", "Don't save", "Save"]);
    w.key_press(egui::Key::Escape);
    w.run_steps(3);
    assert_eq!(w.state().dialog, None);
    assert!(!w.state().closing && loading(w.state()).is_none());
    assert_eq!(w.state().unsaved(), ["tracks", "faults"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("not read".into())
    }
}

fn drop_files(w: &mut Side, paths: &[PathBuf]) {
    w.input_mut().dropped_files = paths.iter().map(|p| Arc::new(Dropped(p.clone())) as egui::DroppedFileHandle).collect();
    w.step();
    w.input_mut().dropped_files.clear();
    w.run_steps(3);
}

#[test]
fn dropped_files_ask_too_and_leave_an_open_question_alone() {
    let dir = settings_folder("drop");
    let (b, c) = (dir.join("Side B.wav"), dir.join("Side C.wav"));
    let mut app = saving_app(&dir);
    cut_and_mark(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    drop_files(&mut w, &[b.clone(), c.clone()]);
    assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Open(b.clone()))), "the first of them");
    assert_eq!(loading(w.state()), None);
    drop_files(&mut w, std::slice::from_ref(&c));
    assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Open(b))));
    assert_eq!(toast_text(w.state()), "Answer the question first");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_time_still_being_typed_counts_before_closing() {
    let dir = settings_folder("typed");
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    let start = w.state().slices()[1].0;
    w.get_by_label("Start of track 2").click();
    w.run_steps(3);
    w.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    w.get_by_label("Start of track 2").type_text(&format!("{}", start + 1.0));
    w.run_steps(2);
    assert!(canceled(&request_close(&mut w)));
    assert!((w.state().slices()[1].0 - (start + 1.0)).abs() < 0.001, "the time is taken");
    assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Close)));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn leaving_keeps_the_search_and_the_release_until_the_side_arrives() {
    let dir = settings_folder("cancel-jobs");
    let b = dir.join("Side B.wav");
    let mut app = saving_app(&dir);
    job(&mut app);
    release_job(&mut app);
    let ctx = egui::Context::default();
    app.leave(&ctx, Leave::Open(b.clone()));
    assert!(app.fault_job.is_some() && app.discogs_job.is_some());
    let slot = on_its_way(&mut app, &b);
    let mut w = drawn(app, [1440.0, 900.0]);
    arrive(&mut w, &slot, &b);
    assert_eq!(file_of(w.state()), "Side B.wav");
    assert!(w.state().fault_job.is_none() && w.state().discogs_job.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replacing_track_files_is_asked_in_the_window() {
    let dir = settings_folder("export-replace");
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    std::fs::write(out.join("01 - Track 01.flac"), "mine").unwrap();
    let mut app = saving_app(&dir);
    app.out_dir = Some(out.clone());
    app.dialog = Some(Dialog::Export);
    let mut w = drawn(app, [1440.0, 2000.0]);
    answer(&mut w, "Export");
    assert!(w.query_by_label("Replace 1 file?").is_some());
    assert!(w.state().export_job.is_none());
    answer(&mut w, "Cancel");
    assert_eq!(w.state().dialog, Some(Dialog::Export), "back to the export");
    assert_eq!(read(&out, "01 - Track 01.flac"), "mine");
    answer(&mut w, "Export");
    answer(&mut w, "Replace");
    assert_eq!(w.state().dialog, None);
    wait_export(&mut w);
    assert_eq!(audio::load_with(&out.join("01 - Track 01.flac"), |_| Err("ffmpeg not found".into())).unwrap().channels, 2, "replaced");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_fault_list_problem_shows_in_repair_too() {
    let dir = settings_folder("fault-panel");
    std::fs::write(dir.join("Side A-faults.txt"), "no list").unwrap();
    let mut app = saving_app(&dir);
    app.tool = Some(Tool::Repair);
    let w = drawn(app, [1440.0, 900.0]);
    let said = |w: &Side, text: &str| w.query_all_by_label(text).count();
    assert_eq!(said(&w, "Can't load the fault list"), 2, "the bar and the panel");

    let mut app = saving_app(&dir.join("missing"));
    app.add_fault(20.0, 21.0);
    let ctx = egui::Context::default();
    app.sidecar = crate::export::SidecarChoice { cue: false, llc: false, markers: false };
    app.save(&ctx, None);
    app.problem = None;
    app.tool = Some(Tool::Repair);
    let w = drawn(app, [1440.0, 900.0]);
    assert_eq!(said(&w, "Side A-faults.txt not saved"), 1, "still in the panel");
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ a re-split and the titles

#[test]
fn a_names_file_keeps_winning_after_a_new_split() {
    let dir = settings_folder("resplit-names");
    std::fs::write(dir.join("Album Side A-tracks.txt"), "One\nTwo\nThree\n").unwrap();
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    app.set_release(super::titles::demo_release(&[5, 5]));
    open_side(&mut app, &dir.join("Album Side A.wav"));
    app.discogs.as_mut().unwrap().side = Some("A".into());
    app.redetect("Split again");
    assert_eq!(app.titles[..3], ["One", "Two", "Three"]);
    assert_eq!(app.titles[3..], app.release_titles()[3..]);

    // A release loaded by hand afterwards is what the person asked for.
    app.set_release(super::titles::demo_release(&[5, 5]));
    app.redetect("Split again");
    assert_eq!(app.titles, app.release_titles());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn typed_titles_stay_with_the_track_that_starts_at_the_same_place() {
    // Which of the cuts a split into fewer tracks keeps.
    let mut fewer = released_app();
    fewer.settings.track_count = 4;
    fewer.redetect("Split again");
    let mut app = released_app();
    let kept = |t: f64| fewer.cuts.iter().position(|c| (c.pos - t).abs() < 1.0);
    let old = (0..app.cuts.len()).rev().find(|&i| kept(app.cuts[i].pos).is_some_and(|j| j != i)).expect("a cut that moves up");
    app.titles[old + 1] = "Typed".into();
    app.album = "Typed - Album".into();
    let start = app.cuts[old].pos;
    app.settings.track_count = 4;
    app.redetect("Split again");
    let at = app.cuts.iter().position(|c| (c.pos - start).abs() < 1.0).expect("the pause is still a cut") + 1;
    assert_eq!(app.titles[at], "Typed");
    assert_eq!(app.album, "Typed - Album");
    assert_eq!(app.titles.iter().filter(|t| *t == "Typed").count(), 1);

    // Without a release it keeps its number where no track starts there any more.
    let mut app = demo_app();
    app.titles[1] = "Typed".into();
    app.settings.pre_roll += 0.1;
    app.side_start -= 30.0;
    app.cuts.iter_mut().for_each(|c| c.pos += 3.0);
    app.redetect("Split again");
    assert_eq!(app.titles[1], "Typed");
    assert_eq!(app.titles[0], "Track 01");

    // A track more in front moves it along with its music.
    let mut app = demo_app();
    app.add_cut(second_track_middle(&app));
    app.titles[3] = "Third".into();
    let start = app.cuts[2].pos;
    app.redetect("Split again");
    assert_eq!(app.titles[2], "Third", "{:?}", app.titles);
    assert_eq!(app.cuts[1].pos, start);
}

// ------------------------------------------------------------------ a load that finishes

/// Another side is on its way, as after "Don't save".
fn on_its_way(app: &mut SlicerApp, path: &std::path::Path) -> super::LoadSlot {
    let slot = super::LoadSlot::default();
    app.loading = Some((path.file_name().unwrap().to_string_lossy().into_owned(), slot.clone()));
    slot
}

fn arrive(w: &mut Side, slot: &super::LoadSlot, path: &std::path::Path) {
    *slot.lock().unwrap() = Some(Ok(demo_side_at(path)));
    w.run_steps(3);
}

fn file_of(app: &SlicerApp) -> String {
    app.side_path().unwrap().file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn a_load_that_finishes_waits_for_the_answer() {
    for choice in ["Replace", "Cancel"] {
        let dir = settings_folder("late-load");
        std::fs::write(dir.join("Side A.cue"), "my own sheet").unwrap();
        let b = dir.join("Side B.wav");
        let mut app = saving_app(&dir);
        cut_and_mark(&mut app);
        let cuts = app.cuts.len();
        let slot = on_its_way(&mut app, &b);
        let mut w = drawn(app, [1440.0, 900.0]);
        request_close(&mut w);
        answer(&mut w, "Save");
        arrive(&mut w, &slot, &b);
        assert!(matches!(w.state().dialog, Some(Dialog::Replace { .. })), "{choice}: {:?}", w.state().dialog);
        assert_eq!((file_of(w.state()).as_str(), w.state().cuts.len()), ("Side A.wav", cuts));
        answer(&mut w, choice);
        assert_eq!((file_of(w.state()).as_str(), w.state().cuts.len()), ("Side A.wav", cuts), "{choice}");
        if choice == "Replace" {
            assert!(w.state().closing);
            assert!(read(&dir, "Side A.cue").contains("TRACK 01 AUDIO"));
            assert!(!canceled(&request_close(&mut w)));
        } else {
            assert!(w.state().dialog.is_none() && w.state().loading.is_none(), "the recording is kept");
            assert_eq!(w.state().unsaved(), ["tracks", "faults"]);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn a_load_that_finishes_leaves_the_question_about_a_second_file() {
    for choice in ["Save", "Cancel"] {
        let dir = settings_folder("late-drop");
        let (b, c) = (dir.join("Side B.wav"), dir.join("Side C.wav"));
        let mut app = saving_app(&dir);
        cut_and_mark(&mut app);
        let slot = on_its_way(&mut app, &b);
        let mut w = drawn(app, [1440.0, 900.0]);
        drop_files(&mut w, std::slice::from_ref(&c));
        arrive(&mut w, &slot, &b);
        assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Open(c.clone()))), "{choice}");
        assert_eq!(file_of(w.state()), "Side A.wav");
        answer(&mut w, choice);
        assert_eq!(file_of(w.state()), "Side A.wav", "{choice}: B is not wanted any more");
        if choice == "Save" {
            assert_eq!(loading(w.state()), Some("Side C.wav"));
            assert!(dir.join("Side A.cue").exists());
        } else {
            assert!(w.state().loading.is_none());
            assert_eq!(w.state().unsaved(), ["tracks", "faults"]);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    // Without a question the side that arrives is taken, and a failed save drops it.
    let dir = settings_folder("late-plain");
    let b = dir.join("Side B.wav");
    let mut app = saving_app(&dir);
    let slot = on_its_way(&mut app, &b);
    let mut w = drawn(app, [1440.0, 900.0]);
    arrive(&mut w, &slot, &b);
    assert_eq!(file_of(w.state()), "Side B.wav");
    let mut app = saving_app(&dir.join("missing"));
    cut_and_mark(&mut app);
    let slot = on_its_way(&mut app, &b);
    let mut w = drawn(app, [1440.0, 900.0]);
    request_close(&mut w);
    answer(&mut w, "Save");
    arrive(&mut w, &slot, &b);
    assert_eq!(file_of(w.state()), "Side A.wav", "what was not saved stays");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_fault_list_holding_more_than_the_marks_is_asked_about() {
    const HEAD: &str = "Marker file version: 1\r\nTime format: Time\r\n";
    let points = format!("{HEAD}Listen here\t00:00:10,00000000\t\t\r\nDust\t00:00:12,00000000\t00:00:12,00000000\t\r\n");
    let named = format!("{HEAD}Scratch by the label\t00:00:20,00000000\t00:00:21,00000000\t\r\n");
    let ctx = egui::Context::default();
    for list in [points, named] {
        let dir = settings_folder("hand-faults");
        let path = dir.join("Side A-faults.txt");
        std::fs::write(&path, &list).unwrap();
        let mut app = saving_app(&dir);
        if app.faults.is_empty() {
            app.add_fault(20.0, 21.0);
        }
        for again in [false, true] {
            if again {
                app.load_faults_from(&path);
                app.add_fault(30.0, 31.0);
            }
            app.save(&ctx, None);
            let Some(Dialog::Replace { files, .. }) = app.dialog.take() else { panic!("no question: {list}") };
            assert_eq!(files, ["Side A-faults.txt"]);
            assert_eq!(read(&dir, "Side A-faults.txt"), list);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Where on the "Track count" rail `tracks` is, as `slide` counts.
fn track_count_share(w: &Side, tracks: f32) -> f32 {
    let width = w.get_by_label("Track count").rect().width();
    (7.0 + tracks / 60.0 * (width - 14.0)) / width
}

#[test]
fn typed_titles_come_back_within_one_slider_gesture() {
    for names_file in [false, true] {
        let dir = settings_folder("gesture");
        if names_file {
            std::fs::write(dir.join("Side A-tracks.txt"), "One\nTwo\nThree\nFour\nFive\nSix\n").unwrap();
        }
        let mut app = saving_app(&dir);
        app.settings.track_count = 5;
        app.redetect("Split again");
        for (i, title) in app.titles.iter_mut().enumerate().skip(1) {
            *title = format!("Typed {}", i + 1);
        }
        app.record("Titles typed");
        let before = app.titles.clone();
        let mut w = drawn(app, [1440.0, 900.0]);
        let shares = [track_count_share(&w, 5.0), track_count_share(&w, 3.0), track_count_share(&w, 5.0)];
        slide(&mut w, "Track count", &shares[..2]);
        assert_eq!((w.state().settings.track_count, w.state().titles.len()), (3, 3));
        w.state_mut().undo();
        w.run_steps(3);
        slide(&mut w, "Track count", &shares);
        assert_eq!(w.state().settings.track_count, 5);
        assert_eq!(w.state().titles, before, "names file: {names_file}");
        if names_file {
            assert_eq!(w.state().titles[0], "One");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn every_title_survives_the_names_file() {
    use crate::export::{names_text, parse_track_names};
    for title in [
        "99 Luftballons", "1. FC", "A1", "A1 Intro", "-Dash", "- Dash", "Trailing,", "", "   ", " Lead", "Trail ",
        "Tab\there", "Überall – 東京", "\u{feff}Mark", "# Vinyl Slicer: exact titles", "07",
    ] {
        for at in 0..3 {
            let mut titles = vec!["First".to_string(), "Second".into(), "Third".into()];
            titles[at] = title.into();
            assert_eq!(parse_track_names(&names_text(&titles)), titles, "{title:?} at {at}");
        }
    }
    // Plain titles are written as before.
    assert_eq!(names_text(&["One".into(), "Two".into()]), "One\r\nTwo\r\n");
    assert_eq!(names_text(&["99 Luftballons".into()]), "01 99 Luftballons\r\n");

    // Saved, opened again: the same titles.
    let dir = settings_folder("awkward");
    let mut app = saving_app(&dir);
    app.titles[0] = "99 Luftballons".into();
    app.titles[1] = String::new();
    app.titles[2] = " -x, ".into();
    let want = app.titles.clone();
    app.save(&egui::Context::default(), None);
    assert!(app.unsaved().is_empty(), "{:?}", app.problem.as_ref().map(|p| &p.what));
    let again = saving_app(&dir);
    assert_eq!(again.titles, want);
    assert!(again.unsaved().is_empty());

    // A line break cannot be one line of a file: it stays unsaved, the others keep their place.
    for f in files_in(&dir) {
        std::fs::remove_file(dir.join(f)).unwrap();
    }
    let mut app = saving_app(&dir);
    app.titles[1] = "Two\nLines".into();
    app.save(&egui::Context::default(), Some(Leave::Close));
    assert!(!app.closing);
    assert_eq!(app.unsaved(), ["titles"]);
    let p = app.problem.as_ref().expect("a problem");
    assert_eq!((p.what.as_str(), p.fix.as_str()), ("Title of track 2 not saved", "Type it again without a line break."));
    assert_eq!(parse_track_names(&read(&dir, "Side A-tracks.txt")).len(), app.titles.len());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_cue_sheet_alone_does_not_hold_the_last_end() {
    let dir = settings_folder("last-end");
    let ctx = egui::Context::default();
    let cue_only = crate::export::SidecarChoice { cue: true, llc: false, markers: false };
    let mut app = saving_app(&dir);
    app.sidecar = cue_only;
    app.add_cut(second_track_middle(&app));
    app.save(&ctx, None);
    assert!(app.unsaved().is_empty(), "every other end is the next INDEX 00");
    assert!(app.problem.is_none());

    for post_roll in [false, true] {
        // Without lists, the side opens with detected cuts.
        for f in files_in(&dir) {
            std::fs::remove_file(dir.join(f)).unwrap();
        }
        let mut app = saving_app(&dir);
        app.sidecar = cue_only;
        if post_roll {
            app.settings.post_roll += 0.5;
            app.sync_detection();
        } else {
            let last = app.slices().len() - 1;
            let end = app.slices()[last].1;
            app.end_overrides.insert(last, end - 1.0);
        }
        app.save(&ctx, Some(Leave::Close));
        assert!(!app.closing, "post-roll: {post_roll}");
        assert_eq!(app.unsaved(), ["tracks"]);
        let p = app.problem.as_ref().expect("a problem");
        assert_eq!((p.what.as_str(), p.fix.as_str()), ("Last track's end not saved", "Also choose RX marker list in the Save menu."));
        app.sidecar.markers = true;
        app.save(&ctx, Some(Leave::Close));
        assert!(app.closing && app.unsaved().is_empty() && app.problem.is_none());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_a_missing_file_needs_no_question() {
    let dir = settings_folder("unseen");
    assert!(!super::save::could_lose(&dir.join("new.txt"), b"x", None));
    // A name the system cannot even look at.
    #[cfg(windows)]
    assert!(super::save::could_lose(&dir.join("a<b.txt"), b"x", None));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_link_stays_a_link() {
    let dir = settings_folder("link");
    let (target, link) = (dir.join("real.txt"), dir.join("link.txt"));
    std::fs::write(&target, "old").unwrap();
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(&target, &link);
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&target, &link);
    match made {
        Ok(()) => {
            crate::export::replace_file(&link, b"new").unwrap();
            assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
            assert_eq!(read(&dir, "real.txt"), "new");
        }
        Err(e) => eprintln!("SKIPPED a_link_stays_a_link: no right to make a link ({e})"),
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_load_that_finishes_waits_for_a_save_that_is_due() {
    let dir = settings_folder("late-due");
    let b = dir.join("Side B.wav");
    let mut app = saving_app(&dir);
    cut_and_mark(&mut app);
    let slot = on_its_way(&mut app, &b);
    let mut w = drawn(app, [1440.0, 900.0]);
    // As after Enter on a button: the save happens at the end of the next frame.
    w.state_mut().pending = Some(super::save::Pending::Save(Some(Leave::Close)));
    arrive(&mut w, &slot, &b);
    assert_eq!(file_of(w.state()), "Side A.wav");
    assert!(w.state().closing && dir.join("Side A.cue").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ what a slider remembers

/// Five tracks, each but the first named by hand.
fn typed_side(dir: &std::path::Path) -> SlicerApp {
    let mut app = saving_app(dir);
    app.settings.track_count = 5;
    app.redetect("Split again");
    for (i, title) in app.titles.iter_mut().enumerate().skip(1) {
        *title = format!("Typed {}", i + 1);
    }
    app.record("Titles typed");
    app
}

/// Where the pointer is for `tracks` on the "Track count" rail.
fn track_count_at(w: &Side, tracks: f32) -> egui::Pos2 {
    let r = w.get_by_label("Track count").rect();
    egui::pos2(r.left() + track_count_share(w, tracks) * r.width(), r.center().y)
}

fn move_to(w: &mut Side, tracks: f32) {
    let at = track_count_at(w, tracks);
    w.hover_at(at);
    w.run_steps(2);
    assert_eq!(w.state().settings.track_count, tracks as u32);
}

/// Presses the "Track count" rail at `from` and holds.
fn press_count(w: &mut Side, from: f32) {
    let at = track_count_at(w, from);
    w.drag_at(at);
    w.run_steps(2);
}

fn let_go(w: &mut Side, tracks: f32) {
    let at = track_count_at(w, tracks);
    w.drop_at(at);
    w.run_steps(3);
}

/// 5 to 3 to 5 in one drag: it ends where it began.
fn there_and_back(w: &mut Side) {
    press_count(w, 5.0);
    move_to(w, 3.0);
    move_to(w, 5.0);
    let_go(w, 5.0);
}

#[test]
fn a_finished_gesture_is_not_remembered_on_the_same_side() {
    let dir = settings_folder("left-same");
    let mut w = drawn(typed_side(&dir), [1440.0, 900.0]);
    there_and_back(&mut w);
    let app = w.state_mut();
    app.titles[1] = "New name".into();
    app.record("Title typed");
    for by in [1.0, 2.0] {
        let end = app.slices()[0].1;
        app.end_overrides.insert(0, end - by);
        app.edited = true;
        app.record("End moved");
        app.redetect("Split again");
        assert_eq!(app.titles[1], "New name", "{:?}", app.titles);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_finished_gesture_is_not_remembered_on_another_side() {
    let dir = settings_folder("left-other");
    let mut w = drawn(typed_side(&dir), [1440.0, 900.0]);
    there_and_back(&mut w);
    open_side(w.state_mut(), &dir.join("Side B.wav"));
    w.run_steps(3);
    button(&w, "Reset").click();
    w.run_steps(3);
    assert!(!w.state().titles.iter().any(|t| t.starts_with("Typed")), "{:?}", w.state().titles);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_release_that_arrives_in_a_live_drag_counts() {
    let dir = settings_folder("live-release");
    let mut app = typed_side(&dir);
    app.tool = Some(Tool::Split);
    let slot = release_job(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    press_count(&mut w, 5.0);
    move_to(&mut w, 3.0);
    *slot.lock().unwrap() = Some(Ok(super::titles::demo_release(&[5])));
    w.run_steps(3);
    let release = w.state().release_titles();
    assert_eq!(w.state().titles, release[..3], "the release is there");
    move_to(&mut w, 4.0);
    move_to(&mut w, 5.0);
    let_go(&mut w, 5.0);
    assert_eq!(w.state().titles, release, "nothing from before it comes back");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn undo_in_a_live_drag_and_another_drag_start_from_what_is_there() {
    let dir = settings_folder("live-undo");
    let mut w = drawn(typed_side(&dir), [1440.0, 900.0]);
    let before = w.state().titles.clone();
    press_count(&mut w, 5.0);
    move_to(&mut w, 3.0);
    w.state_mut().undo();
    w.run_steps(3);
    // The button is still down: the next move is another gesture.
    move_to(&mut w, 5.0);
    let_go(&mut w, 5.0);
    assert_eq!(w.state().titles, before);
    w.state_mut().titles[1] = "New name".into();
    w.state_mut().record("Title typed");
    let want = w.state().titles.clone();
    there_and_back(&mut w);
    assert_eq!(w.state().titles, want);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_drag_whose_panel_went_away_is_over() {
    let dir = settings_folder("live-panel");
    let mut w = drawn(typed_side(&dir), [1440.0, 900.0]);
    press_count(&mut w, 5.0);
    move_to(&mut w, 3.0);
    let three = w.state().titles.clone();
    let at = track_count_at(&w, 3.0);
    w.state_mut().tool = Some(Tool::Titles);
    w.run_steps(3);
    w.drop_at(at);
    w.run_steps(3);
    w.state_mut().tool = Some(Tool::Split);
    w.run_steps(3);
    button(&w, "Reset").click();
    w.run_steps(3);
    let titles = &w.state().titles;
    assert!(titles.iter().filter(|t| t.starts_with("Typed")).all(|t| three.contains(t)), "{three:?} -> {titles:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ export

/// Draws until the export thread has ended and the window has taken its result.
fn wait_export(w: &mut Side) {
    let since = std::time::Instant::now();
    while w.state().export_job.is_some() {
        assert!(since.elapsed().as_secs() < 120, "the export does not end");
        std::thread::sleep(std::time::Duration::from_millis(10));
        w.step();
    }
    w.run_steps(3);
}

/// Holds the export thread after the track `i`. `wait` returns once it is there, and it
/// goes on when `go` is called (or the hold is dropped).
struct Hold {
    reached: std::sync::mpsc::Receiver<()>,
    go: std::sync::mpsc::Sender<()>,
}

impl Hold {
    fn after(app: &mut SlicerApp, i: usize) -> Self {
        let (at, reached) = std::sync::mpsc::channel();
        let (go, gate) = std::sync::mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        app.after_track = Some(Arc::new(move |done| {
            if done == i {
                let _ = at.send(());
                let _ = gate.lock().unwrap().recv();
            }
        }));
        Self { reached, go }
    }

    fn wait(&self) {
        self.reached.recv_timeout(std::time::Duration::from_secs(120)).expect("the export reaches the track");
    }

    fn go(&self) {
        self.go.send(()).unwrap();
    }
}

/// The demo side that exports into `dir`\out.
fn exporting_app(dir: &std::path::Path) -> SlicerApp {
    let mut app = demo_app();
    app.spectro_mix = 0.0;
    app.out_dir = Some(dir.join("out"));
    assert_eq!(app.cuts.len() + 1, 5, "the demo side has five tracks");
    app
}

fn start_export_by_hand(w: &mut Side) {
    button(w, "Export…").click();
    w.run_steps(3);
    answer(w, "Export");
}

#[test]
fn a_canceled_export_keeps_whole_files_only() {
    let dir = settings_folder("export-cancel");
    let out = dir.join("out");
    let mut app = exporting_app(&dir);
    let hold = Hold::after(&mut app, 0);
    let first = app.slices()[0];
    let mut w = drawn(app, [1440.0, 900.0]);
    start_export_by_hand(&mut w);
    hold.wait();
    w.run_steps(3);
    button(&w, "Cancel export").click();
    w.run_steps(3);
    hold.go();
    wait_export(&mut w);
    assert_eq!(toast_text(w.state()), "Export canceled");
    assert!(w.state().problem.is_none());
    assert_eq!(files_in(&out), ["01 - Track 01.flac"]);
    let read = audio::load_with(&out.join("01 - Track 01.flac"), |_| Err("ffmpeg not found".into())).unwrap();
    assert!((read.duration() - (first.1 - first.0)).abs() < 0.01, "a whole track: {}", read.duration());

    // A second export completes; the file that is there is asked about.
    w.state_mut().after_track = None;
    start_export_by_hand(&mut w);
    assert!(w.query_by_label("Replace 1 file?").is_some());
    answer(&mut w, "Replace");
    wait_export(&mut w);
    assert_eq!(toast_text(w.state()), "Exported, 5 FLAC files");
    assert_eq!(files_in(&out).len(), 5, "{:?}", files_in(&out));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn original_explains_what_it_cannot_do() {
    let dir = settings_folder("export-original");
    let mut app = saving_app(&dir);
    app.ffmpeg = Some("stand-in-ffmpeg".into());
    app.format = Format::Copy;
    app.add_fault(20.0, 21.0);
    app.dialog = Some(Dialog::Export);
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("Original keeps the marked fault.").is_some());
    assert!(!disabled(&w, "Original"));
    w.state_mut().add_fault(40.0, 41.0);
    w.run_steps(3);
    assert!(w.query_by_label("Original keeps the marked faults.").is_some());

    w.state_mut().ffmpeg = None;
    w.run_steps(3);
    assert!(disabled(&w, "Original"));
    assert!(!disabled(&w, "FLAC") && !disabled(&w, "WAV"));
    button(&w, "Original").hover();
    w.run_steps(30);
    assert!(w.query_by_label("Choose ffmpeg in Settings first").is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn export_shows_progress_in_the_top_bar() {
    let status = Arc::new(Mutex::new(ExportStatus { done: 1, total: 5, ..Default::default() }));
    let mut app = demo_app();
    app.export_job = Some(status.clone());
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("Exporting 2 of 5").is_some());
    assert!(w.query_by_label("Export…").is_none());
    button(&w, "Cancel export").click();
    w.run_steps(3);
    assert!(status.lock().unwrap().cancel.load(std::sync::atomic::Ordering::Relaxed));
    assert!(disabled(&w, "Cancel export"), "one click is enough");
}

#[test]
fn canceled_settings_change_nothing() {
    let dir = settings_folder("settings-cancel");
    let mut app = demo_app();
    app.dialog = Some(Dialog::Settings);
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.state().updates.prefs.auto);
    for leave in ["Cancel", "Esc"] {
        w.get_by_label("Check daily").click();
        w.run_steps(3);
        assert!(w.state().updates.prefs.auto, "nothing takes effect before Save settings");
        if leave == "Esc" {
            w.key_press(egui::Key::Escape);
            w.run_steps(3);
        } else {
            answer(&mut w, "Cancel");
        }
        assert_eq!(w.state().dialog, None, "{leave}");
        assert!(w.state().updates.prefs.auto, "{leave}");
        assert!(files_in(&dir).is_empty(), "{leave}: {:?}", files_in(&dir));
        w.state_mut().dialog = Some(Dialog::Settings);
        w.run_steps(3);
    }
    w.get_by_label("Check daily").click();
    w.run_steps(3);
    answer(&mut w, "Save settings");
    assert_eq!(w.state().dialog, None);
    assert!(!w.state().updates.prefs.auto);
    assert!(read(&dir, "updates.txt").contains("auto=0"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What the stand-ins of the Settings dialog were asked to store.
mod stored {
    use std::cell::RefCell;
    use std::path::PathBuf;

    thread_local! {
        pub static TOKEN: RefCell<Vec<Option<String>>> = const { RefCell::new(Vec::new()) };
        pub static FFMPEG: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    pub fn tokens() -> Vec<Option<String>> {
        TOKEN.with_borrow(Clone::clone)
    }
}

/// An obviously made-up token.
const FAKE_TOKEN: &str = "made-up-token-for-tests";

/// The Settings dialog with stand-ins that record instead of storing.
fn settings_app(dir: &std::path::Path) -> SlicerApp {
    stored::TOKEN.with_borrow_mut(Vec::clear);
    stored::FFMPEG.set(Some(dir.join("ffmpeg.exe")));
    let mut app = saving_app(dir);
    app.system.save_token = |t| {
        stored::TOKEN.with_borrow_mut(|s| s.push(Some(t.to_owned())));
        Ok(())
    };
    app.system.remove_token = || {
        stored::TOKEN.with_borrow_mut(|s| s.push(None));
        Ok(())
    };
    app.system.read_token = || match stored::tokens().last() {
        Some(t) => (t.clone(), t.is_some()),
        None => (None, false),
    };
    app.system.pick_ffmpeg = || stored::FFMPEG.with_borrow(Clone::clone);
    app.dialog = Some(Dialog::Settings);
    app
}

/// The field of the token; its label stands above it.
fn token_field(w: &Side) -> egui_kittest::Node<'_> {
    w.query_all_by_label("Discogs token").max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).expect("the token field")
}

#[test]
fn a_token_and_ffmpeg_are_stored_by_save_settings_only() {
    let dir = settings_folder("settings-save");
    let mut w = drawn(settings_app(&dir), [1440.0, 900.0]);
    token_field(&w).click();
    w.run_steps(3);
    token_field(&w).type_text(FAKE_TOKEN);
    w.run_steps(3);
    button(&w, "Choose…").click();
    w.run_steps(3);
    assert!(w.query_by_label("ffmpeg.exe").is_some());
    assert!(stored::tokens().is_empty() && w.state().token.is_none() && w.state().ffmpeg.is_none(), "a draft");
    assert!(files_in(&dir).is_empty(), "{:?}", files_in(&dir));
    for part in ["made-up", "for-tests"] {
        let shown = w.query_all_by(|n| format!("{:?} {:?}", n.label(), n.value()).contains(part)).count();
        assert_eq!(shown, 0, "the typed token is masked: {part}");
    }

    answer(&mut w, "Save settings");
    assert_eq!(w.state().dialog, None);
    assert_eq!(stored::tokens(), [Some(FAKE_TOKEN.to_owned())]);
    assert_eq!(w.state().ffmpeg.as_deref(), Some(dir.join("ffmpeg.exe").as_path()));
    assert_eq!(read(&dir, "ffmpeg-path.txt"), dir.join("ffmpeg.exe").display().to_string());
    assert_eq!(toast_text(w.state()), "Settings saved");
    // Original is possible at once.
    w.state_mut().dialog = Some(Dialog::Export);
    w.run_steps(3);
    assert!(!disabled(&w, "Original"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_that_is_no_ffmpeg_is_not_taken() {
    let dir = settings_folder("settings-no-ffmpeg");
    let mut app = settings_app(&dir);
    app.system.is_ffmpeg = |_| false;
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Choose…").click();
    w.run_steps(3);
    assert!(w.query_by_label("This is not ffmpeg").is_some());
    answer(&mut w, "Save settings");
    assert!(w.state().ffmpeg.is_none() && files_in(&dir).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn removing_the_token_is_part_of_the_draft_and_it_is_never_shown() {
    let dir = settings_folder("settings-remove");
    let mut app = settings_app(&dir);
    app.token = Some(FAKE_TOKEN.into());
    app.token_in_user_env = true;
    let mut w = drawn(app, [1440.0, 900.0]);
    let shows_it = |w: &Side| w.query_all_by(|n| format!("{:?} {:?}", n.label(), n.value()).contains("made")).count();
    assert_eq!(shows_it(&w), 0, "not even in part");
    button(&w, "Remove token").click();
    w.run_steps(3);
    button(&w, "Keep token");
    answer(&mut w, "Cancel");
    assert!(stored::tokens().is_empty() && w.state().token.is_some());

    w.state_mut().dialog = Some(Dialog::Settings);
    w.run_steps(3);
    button(&w, "Remove token").click();
    w.run_steps(3);
    answer(&mut w, "Save settings");
    assert_eq!(stored::tokens(), [None]);
    assert!(w.state().token.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_token_that_cannot_be_saved_keeps_the_dialog() {
    let dir = settings_folder("settings-failed");
    let mut app = settings_app(&dir);
    app.system.save_token = |_| Err("User environment not writable".into());
    let mut w = drawn(app, [1440.0, 900.0]);
    token_field(&w).click();
    w.run_steps(3);
    token_field(&w).type_text(FAKE_TOKEN);
    w.run_steps(3);
    answer(&mut w, "Save settings");
    assert_eq!(w.state().dialog, Some(Dialog::Settings));
    assert!(w.query_by_label("Token not saved").is_some());
    assert_eq!(w.state().settings_draft.as_ref().unwrap().token.as_deref(), Some(FAKE_TOKEN), "not lost");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A newer version, as a check would find it.
fn newer(_: &str, manual: bool) -> crate::update::Checked {
    crate::update::Checked { found: Ok(super::updates::demo_found()), etag: None, manual }
}

#[test]
fn check_now_and_skip_act_at_once_and_download_opens_the_release_page() {
    let dir = settings_folder("updates");
    let mut app = demo_app();
    app.updates.offline = false;
    app.updates.check = newer;
    app.updates.prefs.auto = false;
    app.dialog = Some(Dialog::Settings);
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("Not checked yet").is_some());
    button(&w, "Check now").click();
    let since = std::time::Instant::now();
    while w.state().updates.found.is_none() {
        assert!(since.elapsed().as_secs() < 30);
        w.step();
    }
    w.run_steps(3);
    let found = super::updates::demo_found();
    let version = found.newer[0].version;
    assert!(w.query_by_label(&format!("v{version}")).is_some());
    button(&w, "Download").click();
    w.run_steps(3);
    assert_eq!(w.state().opened, [found.newer[0].url.clone()]);
    button(&w, "Skip").click();
    w.run_steps(3);
    assert!(w.state().updates.announced().is_none());
    assert!(read(&dir, "updates.txt").contains(&format!("skip={version}")));
    answer(&mut w, "Cancel");
    assert!(w.state().updates.announced().is_none(), "Skip is no part of the draft");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_current_version_is_up_to_date() {
    let mut app = demo_app();
    app.updates.found = Some(crate::update::Found::default());
    app.dialog = Some(Dialog::Settings);
    let w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("Up to date").is_some());
    assert!(w.query_by_label("Check now").is_some());
}

// ------------------------------------------------------------------ closing and other sides

fn closes(commands: &[egui::ViewportCommand]) -> bool {
    commands.contains(&egui::ViewportCommand::Close)
}

/// Waits for the export and returns every command the window sent meanwhile.
fn wait_export_commands(w: &mut Side) -> Vec<egui::ViewportCommand> {
    let mut sent = Vec::new();
    let since = std::time::Instant::now();
    while w.state().export_job.is_some() {
        assert!(since.elapsed().as_secs() < 120, "the export does not end");
        std::thread::sleep(std::time::Duration::from_millis(10));
        w.step();
        sent.extend(w.output().viewport_output[&egui::ViewportId::ROOT].commands.clone());
    }
    sent
}

/// An export of the demo side that waits after its first track.
fn held_export(app: SlicerApp) -> (Side, Hold) {
    let mut app = app;
    let hold = Hold::after(&mut app, 0);
    let mut w = drawn(app, [1440.0, 900.0]);
    start_export_by_hand(&mut w);
    hold.wait();
    w.run_steps(3);
    (w, hold)
}

/// The button `name` of the question, and what the window says in the frames after it.
fn answer_closing(w: &mut Side, name: &str) -> Vec<egui::ViewportCommand> {
    let at = w.query_all_by_label(name).map(|n| n.rect()).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap().center();
    let mut sent = Vec::new();
    for pressed in [true, false] {
        let (button, modifiers) = (egui::PointerButton::Primary, egui::Modifiers::NONE);
        w.input_mut().events.push(egui::Event::PointerButton { pos: at, button, pressed, modifiers });
    }
    for _ in 0..3 {
        w.step();
        sent.extend(w.output().viewport_output[&egui::ViewportId::ROOT].commands.clone());
    }
    sent
}

#[test]
fn closing_during_an_export_asks_and_waits_for_the_cleanup() {
    let dir = settings_folder("close-export");
    let (mut w, hold) = held_export(exporting_app(&dir));
    let said = request_close(&mut w);
    assert!(canceled(&said));
    assert_eq!(w.state().dialog, Some(Dialog::CancelExport));
    assert!(w.query_by_label("Cancel the export?").is_some());
    let said = answer_closing(&mut w, "Keep exporting");
    assert!(!closes(&said) && w.state().dialog.is_none());

    request_close(&mut w);
    let said = answer_closing(&mut w, "Cancel export");
    assert!(!closes(&said), "the thread has not stopped yet");
    // Asked again meanwhile: still waiting, no new question.
    assert!(canceled(&request_close(&mut w)));
    assert_eq!(w.state().dialog, None);
    hold.go();
    assert!(closes(&wait_export_commands(&mut w)));
    assert_eq!(files_in(&dir.join("out")), ["01 - Track 01.flac"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn closing_asks_about_the_export_and_then_about_the_side() {
    let dir = settings_folder("close-both");
    let mut app = saving_app(&dir);
    app.out_dir = Some(dir.join("out"));
    cut_and_mark(&mut app);
    let (mut w, hold) = held_export(app);
    request_close(&mut w);
    assert_eq!(w.state().dialog, Some(Dialog::CancelExport), "the export first");
    answer_closing(&mut w, "Cancel export");
    assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Close)), "then the side");
    hold.go();
    wait_export(&mut w);
    assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Close)), "not lost when the export ends");
    let said = answer_closing(&mut w, "Don't save");
    assert!(closes(&said));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_export_that_ends_while_asked_lets_the_close_go_on() {
    let dir = settings_folder("close-ended");
    let (mut w, hold) = held_export(exporting_app(&dir));
    // Only the hold of the first track: the others run through.
    request_close(&mut w);
    assert_eq!(w.state().dialog, Some(Dialog::CancelExport));
    hold.go();
    assert!(closes(&wait_export_commands(&mut w)));
    assert_eq!(files_in(&dir.join("out")).len(), 5);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_export_goes_on_for_its_side_and_names_it() {
    let dir = settings_folder("export-switch");
    let mut app = saving_app(&dir);
    app.out_dir = Some(dir.join("out"));
    let (mut w, hold) = held_export(app);
    open_side(w.state_mut(), &dir.join("Side B.wav"));
    w.run_steps(3);
    assert!(w.query_by_label("Export…").is_none(), "one export at a time");
    let ctx = egui::Context::default();
    w.state_mut().start_export(&ctx, &[]);
    assert_eq!(w.state().export_job.as_ref().unwrap().lock().unwrap().side, "Side A");
    hold.go();
    wait_export(&mut w);
    assert_eq!(toast_text(w.state()), "Side A: exported, 5 FLAC files");
    assert_eq!(files_in(&dir.join("out")).len(), 5);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_long_side_name_fits_the_message() {
    let text = super::of_side("A very long name of a vinyl side, Side A", "exported, 12 FLAC files");
    assert_eq!(text.chars().count(), 40);
    assert!(text.ends_with("…: exported, 12 FLAC files"), "{text}");
}

#[test]
fn a_folder_that_cannot_be_used_stops_before_the_first_track() {
    let dir = settings_folder("export-folder");
    // A chosen folder that is gone is not made again.
    let mut app = exporting_app(&dir);
    app.out_dir_chosen = true;
    app.dialog = Some(Dialog::Export);
    let mut w = drawn(app, [1440.0, 900.0]);
    answer(&mut w, "Export");
    assert_eq!(w.state().problem.as_ref().unwrap().what, "The folder is gone");
    assert_eq!(w.state().problem.as_ref().unwrap().fix, "Choose another folder in Export, then export again.");
    assert!(w.state().export_job.is_none() && files_in(&dir).is_empty());

    // A file where the folder should be.
    std::fs::write(dir.join("out"), "a file").unwrap();
    w.state_mut().dialog = Some(Dialog::Export);
    w.run_steps(3);
    answer(&mut w, "Export");
    assert_eq!(w.state().problem.as_ref().unwrap().what, "Can't write to the folder");
    assert!(w.state().export_job.is_none());

    // The album folder cannot be made: found by the thread, before any track.
    let out = dir.join("chosen");
    std::fs::create_dir(&out).unwrap();
    let mut app = released_app();
    app.out_dir = Some(out.clone());
    app.album_folder = true;
    let tags = app.slice_tags("");
    let album = crate::discogs::album_dir(tags.iter().flatten().next().unwrap());
    let artist = album.components().next().unwrap().as_os_str().to_owned();
    std::fs::write(out.join(&artist), "a file").unwrap();
    app.dialog = Some(Dialog::Export);
    let mut w = drawn(app, [1440.0, 900.0]);
    answer(&mut w, "Export");
    wait_export(&mut w);
    assert_eq!(w.state().problem.as_ref().unwrap().what, "Can't write to the folder");
    assert_eq!(files_in(&out), [artist.to_string_lossy()]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn tracks_of_one_title_get_a_file_each() {
    let dir = settings_folder("export-titles");
    let mut app = exporting_app(&dir);
    for (i, t) in app.titles.iter_mut().enumerate() {
        *t = if i % 2 == 0 { "Same" } else { "SAME" }.into();
    }
    app.dialog = Some(Dialog::Export);
    let mut w = drawn(app, [1440.0, 900.0]);
    answer(&mut w, "Export");
    wait_export(&mut w);
    assert_eq!(files_in(&dir.join("out")), ["01 - Same.flac", "02 - SAME.flac", "03 - Same.flac", "04 - SAME.flac", "05 - Same.flac"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_track_never_replaces_the_side() {
    let dir = settings_folder("export-side");
    let mut app = demo_app();
    let side = dir.join("01 - Track 01.flac");
    std::fs::write(&side, "the side").unwrap();
    open_side(&mut app, &side);
    app.titles[0] = "Track 01".into();
    app.out_dir = Some(dir.clone());
    app.dialog = Some(Dialog::Export);
    let mut w = drawn(app, [1440.0, 900.0]);
    answer(&mut w, "Export");
    assert_eq!(w.state().problem.as_ref().unwrap().what, "A track would replace the recording");
    assert!(w.state().export_job.is_none() && w.state().dialog.is_none());
    assert_eq!(read(&dir, "01 - Track 01.flac"), "the side");
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ what nobody must miss

fn stopped() -> ExportStatus {
    let error = Some("01.flac: the disk is full".to_string());
    ExportStatus { total: 6, finished: true, error, ext: "flac".into(), side: "Side A".into(), ..Default::default() }
}

fn what(app: &SlicerApp) -> Option<&str> {
    app.problem.as_ref().map(|p| p.what.as_str())
}

#[test]
fn a_stopped_export_stays_reported_when_another_side_arrives() {
    let dir = settings_folder("problem-stays");
    let mut app = saving_app(&dir);
    take_export(&mut app, stopped());
    assert_eq!(what(&app), Some("Export stopped"));
    open_side(&mut app, &dir.join("Side B.wav"));
    assert_eq!(what(&app), Some("Side A: export stopped"));
    open_side(&mut app, &dir.join("Side C.wav"));
    assert_eq!(what(&app), Some("Side A: export stopped"));

    // Another problem takes its place for as long as it lasts.
    let mut w = drawn(app, [1440.0, 900.0]);
    w.state_mut().open_failed("Side D.wav", "it is no audio file");
    w.run_steps(3);
    assert_eq!(what(w.state()), Some("Can't open Side D.wav"));
    button(&w, "Dismiss").click();
    w.run_steps(3);
    assert_eq!(what(w.state()), Some("Side A: export stopped"));
    button(&w, "Dismiss").click();
    w.run_steps(3);
    assert_eq!(what(w.state()), None);

    // The next export that succeeds ends it, also behind another problem.
    let app = w.state_mut();
    take_export(app, stopped());
    app.open_failed("Side D.wav", "it is no audio file");
    take_export(app, ExportStatus { error: None, ..stopped() });
    w.run_steps(3);
    button(&w, "Dismiss").click();
    w.run_steps(3);
    assert_eq!(what(w.state()), None);

    // A refusal before an export is about the side it was for.
    w.state_mut().export_refused("The folder is gone", "Choose another.");
    open_side(w.state_mut(), &dir.join("Side E.wav"));
    assert_eq!(what(w.state()), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Makes the second track of a held export fail.
fn block_second_track(dir: &std::path::Path) {
    std::fs::create_dir(dir.join("out").join("02 - Track 02.flac")).unwrap();
}

#[test]
fn a_failure_while_asked_about_closing_keeps_the_window() {
    let dir = settings_folder("close-failed");
    let (mut w, hold) = held_export(exporting_app(&dir));
    request_close(&mut w);
    assert_eq!(w.state().dialog, Some(Dialog::CancelExport));
    block_second_track(&dir);
    hold.go();
    assert!(!closes(&wait_export_commands(&mut w)));
    assert_eq!(w.state().dialog, None);
    assert_eq!(what(w.state()), Some("Export stopped"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_failure_not_yet_seen_when_closing_keeps_the_window() {
    let dir = settings_folder("close-unseen");
    let (mut w, hold) = held_export(exporting_app(&dir));
    block_second_track(&dir);
    hold.go();
    let job = w.state().export_job.clone().unwrap();
    let since = std::time::Instant::now();
    while !job.lock().unwrap().finished {
        assert!(since.elapsed().as_secs() < 120);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let said = request_close(&mut w);
    assert!(canceled(&said) && !closes(&said));
    assert_eq!(w.state().dialog, None);
    assert_eq!(what(w.state()), Some("Export stopped"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_failure_after_cancel_export_was_confirmed_keeps_the_window() {
    let dir = settings_folder("close-confirmed-failed");
    // Waiting for the thread, and already asking about the side.
    for asked_about_side in [false, true] {
        let mut app = saving_app(&dir);
        cut_and_mark(&mut app);
        app.export_job = Some(Arc::new(Mutex::new(ExportStatus { side_no: app.side_no, ..stopped() })));
        app.close_after_export = !asked_about_side;
        app.dialog = asked_about_side.then_some(Dialog::Unsaved(Leave::Close));
        let ctx = egui::Context::default();
        app.poll_export(&ctx);
        assert!(!app.closing && !app.close_after_export, "{asked_about_side}");
        assert_eq!(app.dialog, None);
        assert_eq!(what(&app), Some("Export stopped"));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_dropped_on_the_close_question_waits() {
    let dir = settings_folder("close-drop");
    let (mut w, hold) = held_export(exporting_app(&dir));
    request_close(&mut w);
    drop_files(&mut w, &[dir.join("Side B.wav")]);
    assert_eq!(w.state().dialog, Some(Dialog::CancelExport));
    assert_eq!(toast_text(w.state()), "Answer the question first");
    assert!(loading(w.state()).is_none());
    hold.go();
    wait_export(&mut w);
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ a dropped draft

fn type_fake_token(w: &mut Side) {
    token_field(w).click();
    w.run_steps(3);
    token_field(w).type_text(FAKE_TOKEN);
    // Long enough for the field to keep an undo step.
    w.run_steps(12);
}

/// Opens Settings again and presses undo and redo in the token field.
fn undo_in_new_settings(w: &mut Side) -> Option<String> {
    w.state_mut().dialog = Some(Dialog::Settings);
    w.run_steps(3);
    token_field(w).click();
    w.run_steps(3);
    for key in [egui::Key::Z, egui::Key::Y] {
        w.key_press_modifiers(egui::Modifiers::COMMAND, key);
        w.run_steps(3);
        if let Some(t) = w.state().settings_draft.as_ref().and_then(|d| d.token.clone()) {
            return Some(t);
        }
    }
    None
}

#[test]
fn a_typed_token_cannot_be_undone_back_after_the_dialog() {
    let dir = settings_folder("token-undo");
    for end in ["Save settings", "Cancel", "escape", "outside", "other"] {
        let mut w = drawn(settings_app(&dir), [1440.0, 900.0]);
        type_fake_token(&mut w);
        match end {
            "escape" => {
                for _ in 0..2 {
                    w.key_press(egui::Key::Escape);
                    w.run_steps(3);
                }
            }
            "outside" => click(&mut w, egui::pos2(100.0, 300.0), egui::PointerButton::Primary),
            "other" => w.state_mut().dialog = None,
            button => answer(&mut w, button),
        }
        w.run_steps(3);
        assert_eq!(w.state().dialog, None, "{end}");
        assert!(undo_in_new_settings(&mut w).is_none(), "the token is back after {end}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_typed_token_cannot_be_undone_back_after_remove_token() {
    let dir = settings_folder("token-undo-remove");
    let mut app = settings_app(&dir);
    app.token = Some("another-made-up-one".into());
    app.token_in_user_env = true;
    let mut w = drawn(app, [1440.0, 900.0]);
    type_fake_token(&mut w);
    button(&w, "Remove token").click();
    w.run_steps(3);
    token_field(&w).click();
    w.run_steps(3);
    w.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    w.run_steps(3);
    let draft = w.state().settings_draft.as_ref().unwrap();
    assert!(draft.token.is_none() && draft.remove_token, "the typed token is back");
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ settings that are not written

#[test]
fn a_token_that_cannot_be_saved_applies_nothing_else() {
    let dir = settings_folder("settings-all-or-nothing");
    let mut app = settings_app(&dir);
    app.system.save_token = |_| Err("User environment not writable".into());
    let daily = app.updates.prefs.auto;
    let mut w = drawn(app, [1440.0, 900.0]);
    type_fake_token(&mut w);
    button(&w, "Choose…").click();
    w.run_steps(3);
    w.get_by_label("Check daily").click();
    w.run_steps(3);
    answer(&mut w, "Save settings");
    assert_eq!(w.state().dialog, Some(Dialog::Settings));
    assert!(w.state().ffmpeg.is_none() && w.state().updates.prefs.auto == daily);
    assert!(files_in(&dir).is_empty(), "{:?}", files_in(&dir));
    let draft = w.state().settings_draft.as_ref().unwrap();
    assert!(draft.ffmpeg.is_some() && draft.daily != daily, "the draft is whole");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_setting_that_cannot_be_written_is_a_problem() {
    for (file, problem) in [("ffmpeg-path.txt", "ffmpeg choice not saved"), ("updates.txt", "Daily check not saved")] {
        let dir = settings_folder("settings-unwritable");
        // A folder where the file should be.
        std::fs::create_dir(dir.join(file)).unwrap();
        let app = settings_app(&dir);
        let daily = app.updates.prefs.auto;
        let mut w = drawn(app, [1440.0, 900.0]);
        w.state_mut().toast = None;
        if file == "updates.txt" {
            w.get_by_label("Check daily").click();
        } else {
            button(&w, "Choose…").click();
        }
        w.run_steps(3);
        answer(&mut w, "Save settings");
        assert_eq!(w.state().dialog, Some(Dialog::Settings), "{file}");
        assert!(w.query_by_label(problem).is_some(), "{file}");
        assert!(w.state().toast.is_none(), "{file}");
        assert!(w.state().ffmpeg.is_none() && w.state().updates.prefs.auto == daily, "{file}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn a_review_picture_uses_no_setting_of_this_machine() {
    let app = SlicerApp::fresh(Some(std::env::temp_dir().join("never-written.png")));
    assert_eq!(app.ffmpeg.as_deref(), Some(std::path::Path::new("ffmpeg.exe")));
}

#[test]
fn album_folder_needs_discogs_tags() {
    let mut app = released_app();
    app.discogs_tag = false;
    app.dialog = Some(Dialog::Export);
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.get_by_label("Album folder").accesskit_node().is_disabled());
    w.get_by_label("Discogs tags and names").click();
    w.run_steps(3);
    assert!(!w.get_by_label("Album folder").accesskit_node().is_disabled());
}

#[test]
fn an_export_removes_the_old_temporary_files_of_a_killed_run() {
    let dir = settings_folder("export-stale");
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    let stale = out.join(format!("vinyl-slicer-{}-0.tmp.flac", std::process::id().wrapping_add(1)));
    std::fs::write(&stale, "half").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(48 * 3600);
    std::fs::File::options().write(true).open(&stale).unwrap().set_modified(old).unwrap();
    let mut app = exporting_app(&dir);
    app.dialog = Some(Dialog::Export);
    let mut w = drawn(app, [1440.0, 900.0]);
    answer(&mut w, "Export");
    wait_export(&mut w);
    assert!(!stale.exists());
    assert_eq!(files_in(&out).len(), 5);
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ keyboard and names

/// Gives the control called `name` the keyboard focus, as a screen reader would.
fn focus(w: &mut Side, name: &str) {
    w.get_by_label(name).focus();
    w.run_steps(3);
}

/// The names of what has the focus.
fn focused(w: &Side) -> Vec<String> {
    w.query_all_by(|n| n.is_focused()).filter_map(|n| n.accesskit_node().label()).collect()
}

fn has_focus(w: &Side, name: &str) -> bool {
    focused(w).iter().any(|n| n == name)
}

fn press(w: &mut Side, key: egui::Key) {
    w.key_press(key);
    w.run_steps(3);
}

fn ctrl(w: &mut Side, key: egui::Key) {
    w.key_press_modifiers(egui::Modifiers::COMMAND, key);
    w.run_steps(3);
}

/// The person holds `key` for a few repeats and lets go.
fn hold_key(w: &mut Side, key: egui::Key, modifiers: egui::Modifiers) {
    for _ in 0..4 {
        w.key_down_modifiers(modifiers, key);
        w.step();
    }
    w.key_up_modifiers(modifiers, key);
    w.run_steps(3);
}

/// A side with a step to take back.
fn app_with_a_step() -> SlicerApp {
    let mut app = demo_app();
    app.add_cut(second_track_middle(&app));
    app
}

#[test]
fn space_plays_once_with_a_button_focused() {
    let app = app_with_a_step();
    let cuts = app.cuts.len();
    let mut w = drawn(app, [1440.0, 900.0]);
    for name in ["Undo", "Level and threshold", "Leave out", "Repair"] {
        focus(&mut w, name);
        let (toggles, level, pauses, tool) = (w.state().player.toggles, w.state().level_on, w.state().settings.gapless, w.state().tool);
        press(&mut w, egui::Key::Space);
        assert_eq!(w.state().player.toggles, toggles + 1, "{name}");
        assert_eq!(w.state().cuts.len(), cuts, "{name}: nothing is undone");
        assert_eq!((w.state().level_on, w.state().settings.gapless, w.state().tool), (level, pauses, tool), "{name} is not pressed");
    }
    // Enter presses, and Space does not type it away.
    focus(&mut w, "Undo");
    let toggles = w.state().player.toggles;
    press(&mut w, egui::Key::Enter);
    assert_eq!((w.state().cuts.len(), w.state().player.toggles), (cuts - 1, toggles));
}

#[test]
fn space_types_a_space_in_a_field() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    w.get_by_label("Title of track 2").click();
    w.run_steps(3);
    ctrl(&mut w, egui::Key::A);
    w.get_by_label("Title of track 2").type_text("Low");
    w.run_steps(2);
    w.key_press(egui::Key::Space);
    w.get_by_label("Title of track 2").type_text(" ");
    w.run_steps(3);
    assert_eq!(w.state().player.toggles, 0);
    assert_eq!(w.state().titles[1], "Low ");
}

#[test]
fn space_plays_in_a_dialog_and_enter_presses_its_checkbox() {
    let mut app = demo_app();
    app.dialog = Some(Dialog::Export);
    let fades = app.fades;
    let mut w = drawn(app, [1440.0, 900.0]);
    focus(&mut w, "Fade cuts, 10 ms");
    press(&mut w, egui::Key::Space);
    assert_eq!((w.state().player.toggles, w.state().fades), (1, fades));
    press(&mut w, egui::Key::Enter);
    assert_eq!((w.state().player.toggles, w.state().fades), (1, !fades));
}

#[test]
fn keys_typed_into_a_field_are_no_shortcuts() {
    let mut app = app_with_a_step();
    app.add_fault(20.0, 21.0);
    app.selected = Some(2);
    let (cuts, faults) = (app.cuts.len(), app.faults.len());
    let mut w = drawn(app, [1440.0, 900.0]);
    w.get_by_label("Title of track 2").click();
    // Long enough for the field to keep what it held.
    w.run_steps(12);
    let before = w.state().titles[1].clone();
    w.get_by_label("Title of track 2").type_text("x");
    w.run_steps(12);
    ctrl(&mut w, egui::Key::Z);
    assert_eq!(w.state().titles[1], before, "the text is undone");
    assert_eq!((w.state().cuts.len(), w.state().faults.len()), (cuts, faults), "and nothing else");
    for key in [egui::Key::Delete, egui::Key::M, egui::Key::Home, egui::Key::ArrowUp, egui::Key::ArrowDown] {
        press(&mut w, key);
    }
    assert_eq!((w.state().cuts.len(), w.state().faults.len(), w.state().selected), (cuts, faults, Some(1)));
}

#[test]
fn a_drop_down_takes_no_shortcut() {
    let mut app = titles_app("");
    app.set_release(super::titles::demo_release(&[3, 3, 3, 3]));
    app.add_fault(20.0, 21.0);
    app.tool = Some(Tool::Titles);
    let mut w = drawn(app, [1440.0, 900.0]);
    let name = w.get_by_label_contains("Sides in file: ").accesskit_node().label().unwrap();
    focus(&mut w, &name);
    let (faults, cuts, pos) = (w.state().faults.len(), w.state().cuts.len(), w.state().player.position());
    for key in [egui::Key::Delete, egui::Key::M, egui::Key::Home] {
        press(&mut w, key);
    }
    assert_eq!((w.state().faults.len(), w.state().cuts.len(), w.state().player.position()), (faults, cuts, pos));
    press(&mut w, egui::Key::Space);
    assert_eq!(w.state().player.toggles, 1, "Space has one rule");
}

#[test]
fn arrows_belong_to_the_focused_slider() {
    let mut app = demo_app();
    app.add_fault(20.0, 21.0);
    app.selected = Some(2);
    let mut w = drawn(app, [1440.0, 900.0]);
    focus(&mut w, "Crossfade");
    let before = w.state().faults[0].xfade_ms;
    press(&mut w, egui::Key::ArrowDown);
    assert!(w.state().faults[0].xfade_ms < before);
    assert_eq!(w.state().selected, Some(2));
    assert!(has_focus(&w, "Crossfade"));
    focus(&mut w, "Zoom in");
    press(&mut w, egui::Key::ArrowDown);
    assert_eq!(w.state().selected, Some(2), "a control has the focus");
}

#[test]
fn the_shortcuts_work_with_a_button_focused() {
    let mut app = app_with_a_step();
    app.player.seek(30.0);
    let cuts = app.cuts.len();
    let mut w = drawn(app, [1440.0, 900.0]);
    focus(&mut w, "Zoom in");
    press(&mut w, egui::Key::Home);
    assert!((w.state().player.position() - w.state().side_start).abs() < 0.001);
    ctrl(&mut w, egui::Key::Z);
    assert_eq!(w.state().cuts.len(), cuts - 1);
    ctrl(&mut w, egui::Key::Y);
    assert_eq!(w.state().cuts.len(), cuts);
    ctrl(&mut w, egui::Key::Z);
    w.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
    w.run_steps(3);
    assert_eq!(w.state().cuts.len(), cuts, "Ctrl+Shift+Z is redo too");
    w.state_mut().selected = Some(2);
    press(&mut w, egui::Key::Delete);
    assert_eq!(w.state().cuts.len(), cuts - 1);
    let (s, e) = w.state().slices()[1];
    w.state_mut().player.seek((s + e) / 2.0);
    press(&mut w, egui::Key::M);
    assert_eq!(w.state().cuts.len(), cuts);
}

#[test]
fn delete_takes_the_fault_first() {
    let mut app = demo_app();
    app.add_fault(20.0, 21.0);
    app.selected = Some(2);
    let cuts = app.cuts.len();
    let mut w = drawn(app, [1440.0, 900.0]);
    press(&mut w, egui::Key::Delete);
    assert_eq!((w.state().faults.len(), w.state().cuts.len()), (0, cuts));
    press(&mut w, egui::Key::Delete);
    assert_eq!(w.state().cuts.len(), cuts - 1);
}

#[test]
fn escape_closes_the_topmost_thing() {
    let dir = settings_folder("esc");
    let mut app = saving_app(&dir);
    app.add_fault(20.0, 21.0);
    app.selected = Some(2);
    app.tool = Some(Tool::Repair);
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.state().selected_fault.is_some());
    let start = w.state().slices()[2].0;
    let from = at(&w, start, true) + egui::vec2(8.0, 0.0);
    drag(&mut w, from, from + egui::vec2(60.0, 0.0));
    assert!(w.state().slices()[2].0 > start);
    press(&mut w, egui::Key::Escape);
    assert_eq!(w.state().slices()[2].0, start, "the drag first");
    assert!(w.state().selected_fault.is_some());
    release(&mut w, from);

    focus(&mut w, "Save options");
    press(&mut w, egui::Key::Enter);
    assert!(w.query_by_label("CUE sheet").is_some(), "the menu is open");
    press(&mut w, egui::Key::Escape);
    assert!(w.query_by_label("CUE sheet").is_none());
    assert!(w.state().selected_fault.is_some() && w.state().tool == Some(Tool::Repair));

    w.state_mut().dialog = Some(Dialog::Export);
    w.run_steps(3);
    press(&mut w, egui::Key::Escape);
    assert_eq!(w.state().dialog, None);
    assert!(w.state().selected_fault.is_some());

    press(&mut w, egui::Key::Escape);
    assert_eq!(w.state().selected_fault, None);
    assert_eq!(w.state().tool, Some(Tool::Repair));
    press(&mut w, egui::Key::Escape);
    assert_eq!(w.state().tool, None, "then the panel");
    assert_eq!(w.state().selected, Some(2));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The field called `name`, not the label above it.
fn typed_field<'a>(w: &'a Side, name: &'a str) -> egui_kittest::Node<'a> {
    w.get_by_role_and_label(egui::accesskit::Role::TextInput, name)
}

#[test]
fn escape_ends_typing_first_and_applies_nothing() {
    let mut app = demo_app();
    app.titles[1] = "Low Water".into();
    app.history.reset(app.doc());
    app.tool = Some(Tool::Titles);
    let album = app.album.clone();
    let mut w = drawn(app, [1440.0, 900.0]);
    for name in ["Title of track 2", "Artist - Album", "Start of track 2"] {
        let start = w.state().slices()[1].0;
        typed_field(&w, name).click();
        w.run_steps(3);
        ctrl(&mut w, egui::Key::A);
        typed_field(&w, name).type_text("77");
        w.run_steps(3);
        press(&mut w, egui::Key::Escape);
        assert_eq!(w.state().titles[1], "Low Water", "{name}");
        assert_eq!(w.state().album, album, "{name}");
        assert_eq!(w.state().slices()[1].0, start, "{name}");
        assert_eq!(w.state().tool, Some(Tool::Titles), "{name}: one thing per press");
        assert!(!w.ctx.text_edit_focused(), "{name}");
    }
    assert!(!w.state().history.can_undo(), "nothing was a step");
}

#[test]
fn escape_cancels_a_slider_drag_and_closes_nothing() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    let before = w.state().settings.sensitivity;
    let r = w.get_by_label("Sensitivity").rect();
    w.drag_at(r.center());
    w.run_steps(2);
    w.hover_at(egui::pos2(r.right() - 10.0, r.center().y));
    w.run_steps(2);
    assert_ne!(w.state().settings.sensitivity, before);
    press(&mut w, egui::Key::Escape);
    assert_eq!(w.state().settings.sensitivity, before);
    assert_eq!(w.state().tool, Some(Tool::Split));
    w.hover_at(egui::pos2(r.left() + 10.0, r.center().y));
    w.run_steps(2);
    assert_eq!(w.state().settings.sensitivity, before, "the canceled drag stays canceled");
    w.drop_at(r.center());
    w.run_steps(12);
    assert_eq!(w.state().settings.sensitivity, before);
    assert!(!w.state().history.can_undo());
}

#[test]
fn escape_cancels_a_drag_of_the_view_slider() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    let before = w.state().spectro_mix;
    let r = w.get_by_label("Wave to Spectrum").rect();
    w.drag_at(r.center());
    w.run_steps(2);
    w.hover_at(egui::pos2(r.right() - 2.0, r.center().y));
    w.run_steps(2);
    assert_ne!(w.state().spectro_mix, before);
    press(&mut w, egui::Key::Escape);
    assert_eq!(w.state().spectro_mix, before);
    assert_eq!(w.state().tool, Some(Tool::Split));
    w.drop_at(r.center());
    w.run_steps(3);
    assert_eq!(w.state().spectro_mix, before);
}

#[test]
fn escape_means_the_safe_answer_in_the_questions() {
    let dir = settings_folder("esc-questions");
    let replace = Dialog::Replace { files: vec!["Side A.cue".into()], then: super::save::Then::Save(None) };
    for dialog in [Dialog::Unsaved(Leave::Close), replace, Dialog::CancelExport] {
        let mut app = saving_app(&dir);
        cut_and_mark(&mut app);
        app.export_job = Some(Arc::new(Mutex::new(ExportStatus { total: 5, ..Default::default() })));
        app.dialog = Some(dialog.clone());
        let mut w = drawn(app, [1440.0, 900.0]);
        let safe = if dialog == Dialog::CancelExport { "Keep exporting" } else { "Cancel" };
        assert_eq!(focused(&w), [safe], "{dialog:?} starts on the safe button");
        press(&mut w, egui::Key::Escape);
        assert_eq!(w.state().dialog, None, "{dialog:?}");
        assert!(!w.state().closing);
        assert!(!w.state().export_job.as_ref().unwrap().lock().unwrap().cancel.load(std::sync::atomic::Ordering::Relaxed));
    }
    assert!(files_in(&dir).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn keys_do_not_act_behind_a_menu() {
    let dir = settings_folder("menu-keys");
    let mut app = saving_app(&dir);
    cut_and_mark(&mut app);
    let (cuts, faults) = (app.cuts.len(), app.faults.len());
    let mut w = drawn(app, [1440.0, 900.0]);
    focus(&mut w, "Save options");
    press(&mut w, egui::Key::Enter);
    for key in [egui::Key::Delete, egui::Key::M, egui::Key::ArrowDown] {
        press(&mut w, key);
    }
    ctrl(&mut w, egui::Key::Z);
    assert_eq!((w.state().cuts.len(), w.state().faults.len()), (cuts, faults));
    press(&mut w, egui::Key::Space);
    assert_eq!(w.state().player.toggles, 1);
    // Tab goes into the menu, and Esc goes back to its arrow.
    focus(&mut w, "Save options");
    press(&mut w, egui::Key::Tab);
    assert_eq!(focused(&w), ["CUE sheet"]);
    press(&mut w, egui::Key::Escape);
    assert_eq!(focused(&w), ["Save options"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_dialog_takes_the_focus_and_gives_it_back() {
    let dir = settings_folder("focus");
    for (opener, first) in [("Export…", "FLAC"), ("Settings", "Discogs token")] {
        let mut app = saving_app(&dir);
        app.format = Format::Flac;
        let mut w = drawn(app, [1440.0, 900.0]);
        focus(&mut w, opener);
        press(&mut w, egui::Key::Enter);
        assert!(w.state().dialog.is_some(), "{opener}");
        assert_eq!(focused(&w), [first], "{opener}");
        for _ in 0..20 {
            press(&mut w, egui::Key::Tab);
            assert!(!has_focus(&w, "Open…") && !has_focus(&w, opener) && focused(&w).len() == 1, "{opener}: {:?}", focused(&w));
        }
        answer(&mut w, "Cancel");
        w.run_steps(3);
        assert_eq!(w.state().dialog, None);
        assert_eq!(focused(&w), [opener]);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The names Tab goes through, from the start until it comes round.
fn tab_order(w: &mut Side) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..80 {
        press(w, egui::Key::Tab);
        let now = focused(w);
        assert!(now.len() <= 1, "{now:?}");
        let Some(name) = now.into_iter().next() else { continue };
        if seen.first() == Some(&name) {
            break;
        }
        seen.push(name);
    }
    seen
}

#[track_caller]
fn in_order(seen: &[String], names: &[&str]) {
    let at: Vec<usize> = names.iter().map(|n| seen.iter().position(|s| s == n).unwrap_or_else(|| panic!("{n} is not reached: {seen:?}"))).collect();
    assert!(at.is_sorted(), "{names:?} not in this order: {seen:?}");
}

#[test]
fn tab_follows_the_reading_order() {
    let dir = settings_folder("tab");
    for height in [900.0, 700.0] {
        let mut app = saving_app(&dir);
        cut_and_mark(&mut app);
        app.tool = Some(Tool::Split);
        app.edited = true;
        app.meter.clipped = true;
        let mut w = drawn(app, [1440.0, height]);
        let seen = tab_order(&mut w);
        in_order(&seen, &[
            "Open…", "Go to music start", "Play", "Undo", "Export…", "Settings", "Save cut list", "Save options",
            "Play track", "Join with previous", "Track 1", "Title of track 1", "Start of track 1", "End of track 1", "Track 2",
            "Reset", "Track count", "Track count, type a value", "Sensitivity", "Level and threshold", "Split again",
            "Split, changed", "Repair, changed", "Titles", "File info",
            "Clip, clipped", "Wave", "Wave to Spectrum", "Spectrum", "Zoom in",
        ]);
        assert_eq!(seen.first().map(String::as_str), Some("Open…"));
    }
    let mut app = saving_app(&dir);
    app.tool = Some(Tool::Repair);
    app.add_fault(20.0, 21.0);
    let mut w = drawn(app, [1440.0, 900.0]);
    in_order(&tab_order(&mut w), &["End of track 1", "Bypass", "Load fault list…", "Start", "Recorded", "Remove mark", "Mark at playhead", "Find skips"]);
    w.state_mut().dialog = Some(Dialog::Unsaved(Leave::Close));
    w.run_steps(3);
    // It starts on Cancel, so Tab comes round to it last.
    assert_eq!(tab_order(&mut w), ["Don't save", "Save", "Cancel"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_panel_opened_by_key_keeps_the_focus_on_its_tool() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    focus(&mut w, "Repair");
    press(&mut w, egui::Key::Enter);
    assert_eq!(w.state().tool, Some(Tool::Repair));
    assert_eq!(focused(&w), ["Repair"]);
    press(&mut w, egui::Key::Enter);
    assert_eq!(w.state().tool, None);
    assert_eq!(focused(&w), ["Repair"]);
}

#[test]
fn a_focused_control_scrolls_into_view() {
    let mut w = drawn(demo_app(), [960.0, 600.0]);
    let limit = split_again(&w).top();
    for _ in 0..80 {
        press(&mut w, egui::Key::Tab);
        if has_focus(&w, "Level and threshold") {
            break;
        }
    }
    let at = w.get_by_label("Level and threshold").rect();
    assert!(at.bottom() <= limit, "{at:?} is behind the pinned part at {limit}");
}

#[test]
fn a_held_key_repeats_only_arrows_and_undo() {
    let mut app = demo_app();
    for t in [20.0, 40.0, 60.0] {
        app.add_fault(t, t + 1.0);
    }
    app.select_fault(None, false);
    app.selected = Some(4);
    let cuts = app.cuts.len();
    let mut w = drawn(app, [1440.0, 900.0]);
    hold_key(&mut w, egui::Key::Space, egui::Modifiers::NONE);
    assert_eq!(w.state().player.toggles, 1);
    hold_key(&mut w, egui::Key::Delete, egui::Modifiers::NONE);
    assert_eq!(w.state().cuts.len(), cuts - 1);
    let (s, e) = w.state().slices()[0];
    w.state_mut().player.seek(s + (e - s) / 2.0);
    hold_key(&mut w, egui::Key::M, egui::Modifiers::NONE);
    assert_eq!(w.state().cuts.len(), cuts);
    w.state_mut().selected = Some(4);
    hold_key(&mut w, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(w.state().selected, Some(0));
    ctrl(&mut w, egui::Key::Z);
    ctrl(&mut w, egui::Key::Z);
    focus(&mut w, "Redo");
    // Enter on a button presses it once.
    let steps = w.state().cuts.len();
    hold_key(&mut w, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(w.state().cuts.len().abs_diff(steps), 1);
    // As in 0.7.0: a held Ctrl+Z goes on.
    while w.state().history.can_redo() {
        w.state_mut().redo();
    }
    hold_key(&mut w, egui::Key::Z, egui::Modifiers::COMMAND);
    let mut undone = 0;
    while w.state().history.can_redo() {
        w.state_mut().redo();
        undone += 1;
    }
    assert!(undone > 1, "{undone}");
}

#[test]
fn the_waveform_says_where_it_is() {
    let mut app = demo_app();
    app.selected = Some(2);
    app.player.seek(41.3);
    let mut w = drawn(app, [1440.0, 900.0]);
    let value = |w: &Side| w.get_by_label("Waveform").accesskit_node().value();
    assert_eq!(value(&w).as_deref(), Some("Playhead 0:41.30, track 3 of 5 selected"));
    w.state_mut().selected = None;
    w.run_steps(2);
    assert_eq!(value(&w).as_deref(), Some("Playhead 0:41.30, no track selected"));
}

/// Every control of what `app` shows has a name, and what takes a click is at least 24 by
/// 24. Gives the app back, which is slow to make.
#[track_caller]
fn all_named(app: SlicerApp, size: [f32; 2], menu: bool) -> SlicerApp {
    let mut w = drawn(app, size);
    if menu {
        button(&w, "Save options").click();
        w.run_steps(3);
    }
    assert_eq!(w.unnamed_widgets(), Vec::<String>::new());
    use egui::accesskit::Role;
    let clickable = [Role::Button, Role::CheckBox, Role::Slider, Role::TextInput, Role::PasswordInput, Role::ComboBox];
    let small: Vec<String> = w
        .root()
        .children_recursive()
        .filter(|n| clickable.contains(&n.accesskit_node().role()) && !n.accesskit_node().is_hidden())
        .filter_map(|n| {
            let r = n.rect();
            (r.width() < 23.9 || r.height() < 23.9).then(|| format!("{:?} {:?}", n.accesskit_node().label(), r.size()))
        })
        .collect();
    assert_eq!(small, Vec::<String>::new());
    std::mem::replace(w.state_mut(), SlicerApp::fresh(None))
}

#[test]
fn every_control_has_a_name() {
    let dir = settings_folder("names");
    let mut app = saving_app(&dir);
    cut_and_mark(&mut app);
    app.selected = Some(1);
    app.meter.clipped = true;
    for size in [[960.0, 600.0], [1440.0, 2000.0]] {
        for tool in [Some(Tool::Split), Some(Tool::Repair), Some(Tool::Titles), Some(Tool::Info), None] {
            app.tool = tool;
            app = all_named(app, size, false);
        }
        app = all_named(app, size, true);
        app.tool = Some(Tool::Split);
        app.updates.found = Some(super::updates::demo_found());
        let replace = Dialog::Replace { files: vec!["Side A.cue".into()], then: super::save::Then::Save(None) };
        for dialog in [Dialog::Export, Dialog::Settings, Dialog::Licenses, Dialog::Unsaved(Leave::Close), replace, Dialog::CancelExport] {
            app.dialog = Some(dialog);
            app = all_named(app, size, false);
        }
        app.dialog = None;
        app.updates.found = None;
    }
    app.tool = Some(Tool::Repair);
    app.fault_job = Some(Arc::new(Mutex::new((0.5, None))));
    app.export_job = Some(Arc::new(Mutex::new(ExportStatus { total: 5, ..Default::default() })));
    app.report(About::Browser, "Can't open the browser", "Open the page by hand.");
    all_named(app, [960.0, 600.0], false);
    let mut released = released_app();
    released.tool = Some(Tool::Titles);
    released.open_folds.insert(super::titles::OWN_TAGS.into());
    all_named(released, [1440.0, 2000.0], false);
    all_named(SlicerApp::fresh(None), [960.0, 600.0], false);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_saved_token_cannot_be_undone_back_while_the_dialog_stays() {
    let dir = settings_folder("token-partial");
    let mut w = drawn(settings_app(&dir), [1440.0, 900.0]);
    type_fake_token(&mut w);
    w.get_by_label("Check daily").click();
    w.run_steps(3);
    // A folder that is a file: the daily check cannot be written.
    let blocked = dir.join("blocked");
    std::fs::write(&blocked, "x").unwrap();
    crate::prefs::TEST_DIR.set(Some(blocked));
    answer(&mut w, "Save settings");
    assert_eq!(w.state().dialog, Some(Dialog::Settings), "it stays with the problem");
    assert_eq!(stored::tokens().len(), 1, "the token was saved");
    token_field(&w).click();
    w.run_steps(3);
    for key in [egui::Key::Z, egui::Key::Y] {
        ctrl(&mut w, key);
        assert_eq!(w.state().settings_draft.as_ref().unwrap().token, None, "{key:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ the waveform by keyboard

/// The demo side drawn, with the focus on the waveform and the playhead at 41.3 s.
fn on_the_waveform(mut app: SlicerApp) -> Side {
    app.player.seek(41.3);
    let mut w = drawn(app, [1440.0, 900.0]);
    focus(&mut w, "Waveform");
    assert!(has_focus(&w, "Waveform"));
    w
}

#[track_caller]
fn playhead_at(w: &Side, t: f64) {
    let pos = w.state().player.position();
    assert!((pos - t).abs() < 0.001, "the playhead is at {pos}, not {t}");
}

#[test]
fn the_waveform_is_one_tab_stop_before_the_table() {
    let mut app = demo_app();
    app.tool = Some(Tool::Split);
    let mut w = drawn(app, [1440.0, 900.0]);
    let order = tab_order(&mut w);
    in_order(&order, &["Open…", "Export…", "Waveform", "Title of track 1"]);
    assert_eq!(order.iter().filter(|n| *n == "Waveform").count(), 1);
    assert!(!order.iter().any(|n| n == "Overview"), "{order:?}");
    let stop = w.get_by_label("Waveform").accesskit_node().role();
    assert_eq!(stop, egui::accesskit::Role::Slider);
}

#[test]
fn left_and_right_seek_while_the_waveform_has_the_focus() {
    let mut w = on_the_waveform(demo_app());
    playhead_at(&w, 41.3);
    press(&mut w, egui::Key::ArrowRight);
    playhead_at(&w, 42.3);
    press(&mut w, egui::Key::ArrowLeft);
    playhead_at(&w, 41.3);
    w.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowRight);
    w.run_steps(3);
    playhead_at(&w, 41.4);
    hold_key(&mut w, egui::Key::ArrowRight, egui::Modifiers::NONE);
    playhead_at(&w, 45.4);
    assert!(has_focus(&w, "Waveform"));
    assert!(!w.state().history.can_undo());
    // The selection follows as with a click there.
    let track = w.state().track_at(45.4);
    assert_eq!(w.state().selected, track);
    w.state_mut().player.seek(0.4);
    press(&mut w, egui::Key::ArrowLeft);
    playhead_at(&w, 0.0);
    let end = w.state().duration();
    w.state_mut().player.seek(end - 0.4);
    press(&mut w, egui::Key::ArrowRight);
    playhead_at(&w, end);
}

#[test]
fn the_other_shortcuts_work_on_the_waveform() {
    let mut w = on_the_waveform(demo_app());
    w.state_mut().selected = Some(2);
    press(&mut w, egui::Key::ArrowDown);
    assert_eq!(w.state().selected, Some(3));
    press(&mut w, egui::Key::ArrowUp);
    assert_eq!(w.state().selected, Some(2));
    assert!(has_focus(&w, "Waveform"));
    press(&mut w, egui::Key::Space);
    assert_eq!(w.state().player.toggles, 1);
    w.state_mut().player.stop();
    let middle = second_track_middle(w.state());
    w.state_mut().player.seek(middle);
    let cuts = w.state().cuts.len();
    press(&mut w, egui::Key::M);
    assert_eq!(w.state().cuts.len(), cuts + 1);
}

#[test]
fn left_and_right_elsewhere_do_not_seek() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    w.state_mut().player.seek(41.3);
    for key in [egui::Key::ArrowLeft, egui::Key::ArrowRight, egui::Key::ArrowRight] {
        press(&mut w, key);
    }
    playhead_at(&w, 41.3);
    focus(&mut w, "Zoom in");
    press(&mut w, egui::Key::ArrowRight);
    playhead_at(&w, 41.3);
}

#[test]
fn the_view_follows_a_seek() {
    let mut app = demo_app();
    app.view_start = 35.0;
    app.view_len = 7.0;
    let mut w = on_the_waveform(app);
    press(&mut w, egui::Key::ArrowRight);
    let shows = |w: &Side| {
        let (app, pos) = (w.state(), w.state().player.position());
        app.view_start < pos && pos < app.view_start + app.view_len
    };
    assert!(shows(&w) && w.state().view_start > 35.0, "{}", w.state().view_start);
    for _ in 0..10 {
        press(&mut w, egui::Key::ArrowLeft);
        assert!(shows(&w));
    }
    assert_eq!(w.state().view_len, 7.0);
}

#[test]
fn a_click_on_the_waveform_keeps_the_keys_and_shows_no_focus() {
    for tabbed in [false, true] {
        let mut app = demo_app();
        app.add_fault(20.0, 21.0);
        app.selected_fault = None;
        let mut w = drawn(app, [1440.0, 900.0]);
        if tabbed {
            focus(&mut w, "Waveform");
        }
        let lane = w.get_by_label("Waveform").rect();
        w.drag_at(lane.center());
        w.drop_at(lane.center());
        w.run_steps(20);
        assert_eq!(focused(&w), Vec::<String>::new(), "tabbed: {tabbed}");
        press(&mut w, egui::Key::Space);
        assert_eq!(w.state().player.toggles, 1);
        w.state_mut().player.stop();
        w.state_mut().selected = Some(2);
        press(&mut w, egui::Key::ArrowDown);
        assert_eq!(w.state().selected, Some(3));
        let cuts = w.state().cuts.len();
        press(&mut w, egui::Key::Delete);
        assert_eq!(w.state().cuts.len(), cuts - 1);
    }
}

#[test]
fn escape_puts_an_overview_drag_back() {
    let mut app = demo_app();
    app.view_len = 20.0;
    app.view_start = 30.0;
    let mut w = drawn(app, [1440.0, 900.0]);
    let r = w.get_by_label("Overview").rect();
    w.drag_at(r.center());
    w.run_steps(2);
    w.hover_at(egui::pos2(r.right() - 40.0, r.center().y));
    w.run_steps(2);
    assert_ne!(w.state().view_start, 30.0);
    press(&mut w, egui::Key::Escape);
    assert_eq!(w.state().view_start, 30.0);
    assert_eq!(w.state().tool, Some(Tool::Split));
    w.hover_at(egui::pos2(r.left() + 40.0, r.center().y));
    w.run_steps(2);
    w.drop_at(egui::pos2(r.left() + 40.0, r.center().y));
    w.run_steps(12);
    assert_eq!(w.state().view_start, 30.0);
}

#[test]
fn the_buttons_of_a_dialog_share_one_line() {
    let dir = settings_folder("button-rows");
    let replace = Dialog::Replace { files: vec!["Side A.cue".into()], then: super::save::Then::Save(None) };
    let rows: [(Dialog, &[&str]); 5] = [
        (Dialog::Export, &["Cancel", "Export"]),
        (Dialog::Settings, &["Cancel", "Save settings"]),
        (Dialog::Unsaved(Leave::Close), &["Cancel", "Don't save", "Save"]),
        (replace, &["Cancel", "Replace"]),
        (Dialog::CancelExport, &["Keep exporting", "Cancel export"]),
    ];
    for (dialog, names) in rows {
        let mut app = saving_app(&dir);
        cut_and_mark(&mut app);
        app.export_job = (dialog == Dialog::CancelExport).then(|| Arc::new(Mutex::new(ExportStatus { total: 5, ..Default::default() })));
        app.dialog = Some(dialog);
        let w = drawn(app, [1440.0, 900.0]);
        // The bars have buttons of the same names: the dialog's are the lowest ones near
        // its last.
        let last = w.query_all_by_label(names[names.len() - 1]).map(|n| n.rect()).max_by(|a, b| a.center().y.total_cmp(&b.center().y)).unwrap();
        for name in names {
            let line = w.query_all_by_label(name).map(|n| n.rect().center().y).min_by(|a, b| (a - last.center().y).abs().total_cmp(&(b - last.center().y).abs())).unwrap();
            assert!((line - last.center().y).abs() < 0.5, "{name}: {line} is not {}", last.center().y);
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ what counts as typing

#[test]
fn enter_on_save_keeps_the_focus_there() {
    let dir = settings_folder("focus-save");
    let mut app = saving_app(&dir);
    cut_and_mark(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    focus(&mut w, "Save cut list");
    press(&mut w, egui::Key::Enter);
    w.run_steps(3);
    assert!(dir.join("Side A.cue").exists());
    assert!(has_focus(&w, "Save cut list"), "{:?}", focused(&w));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_canceled_picker_keeps_the_focus_on_open() {
    let mut app = demo_app();
    app.pick_side = || None;
    let mut w = drawn(app, [1440.0, 900.0]);
    focus(&mut w, "Open…");
    press(&mut w, egui::Key::Enter);
    w.run_steps(3);
    assert!(has_focus(&w, "Open…"), "{:?}", focused(&w));
}

#[test]
fn closing_with_a_button_focused_and_nothing_unsaved_closes_at_once() {
    let dir = settings_folder("focus-close");
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    focus(&mut w, "Export…");
    assert!(!canceled(&request_close(&mut w)));
    assert_eq!(w.state().dialog, None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn what_is_half_typed_is_applied_before_save_and_before_the_close_question() {
    let dir = settings_folder("focus-typed");
    let type_into = |w: &mut Side, name: &str, text: &str| {
        typed_field(w, name).click();
        w.run_steps(3);
        typed_field(w, name).type_text(text);
        w.run_steps(3);
    };
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    type_into(&mut w, "Title of track 2", "x");
    assert!(canceled(&request_close(&mut w)), "a title");
    assert_eq!(w.state().titles[1], "Track 02x");
    assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Close)));

    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    let end = w.state().slices()[1].1;
    typed_field(&w, "End of track 2").click();
    w.run_steps(3);
    w.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    typed_field(&w, "End of track 2").type_text(&format!("{}", end - 1.0));
    w.run_steps(3);
    let ctx = w.ctx.clone();
    w.state_mut().save(&ctx, None);
    w.run_steps(3);
    assert!((w.state().slices()[1].1 - (end - 1.0)).abs() < 0.01, "a time");
    assert!(w.state().unsaved().is_empty(), "and it is saved");

    // A slider's value field counts too.
    button(&w, "Sensitivity, type a value").click();
    w.run_steps(3);
    w.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    w.event(egui::Event::Text("60".into()));
    w.run_steps(3);
    let ctx = w.ctx.clone();
    w.state_mut().save(&ctx, None);
    w.run_steps(3);
    assert!((w.state().settings.sensitivity - 0.6).abs() < 0.001, "{}", w.state().settings.sensitivity);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn keys_do_not_edit_under_a_drag() {
    let mut app = demo_app();
    app.spectro_mix = 0.0;
    app.add_cut(second_track_middle(&app));
    app.selected = Some(3);
    let mut w = drawn(app, [1440.0, 900.0]);
    let start = w.state().slices()[3].0;
    let (from, to) = (at(&w, start, true) + egui::vec2(6.0, 0.0), at(&w, start + 2.0, true) + egui::vec2(6.0, 0.0));
    drag(&mut w, from, to);
    assert!(matches!(w.state().drag, Some(super::Drag::Handle(_))));
    let held = (w.state().cuts.len(), w.state().faults.len(), w.state().history.can_redo());
    for (modifiers, key) in [
        (egui::Modifiers::COMMAND, egui::Key::Z),
        (egui::Modifiers::COMMAND, egui::Key::Y),
        (egui::Modifiers::NONE, egui::Key::Delete),
        (egui::Modifiers::NONE, egui::Key::M),
    ] {
        w.key_press_modifiers(modifiers, key);
        w.run_steps(3);
        assert_eq!((w.state().cuts.len(), w.state().faults.len(), w.state().history.can_redo()), held, "{key:?}");
        assert!(w.state().drag.is_some(), "{key:?}");
    }
    release(&mut w, to);
}

#[test]
fn escape_leaves_a_button_and_the_waveform_focused() {
    let mut app = demo_app();
    app.add_fault(20.0, 21.0);
    app.tool = Some(Tool::Repair);
    app.selected_fault = Some(0);
    let mut w = on_the_waveform(app);
    press(&mut w, egui::Key::Escape);
    assert_eq!(w.state().selected_fault, None);
    assert!(has_focus(&w, "Waveform"), "{:?}", focused(&w));
    press(&mut w, egui::Key::ArrowRight);
    playhead_at(&w, 42.3);
    focus(&mut w, "Zoom in");
    press(&mut w, egui::Key::Escape);
    assert!(has_focus(&w, "Zoom in"), "{:?}", focused(&w));
}

#[test]
fn tab_after_enter_in_a_field_goes_on_from_there() {
    for (field, next, back) in [("Title of track 2", "Start of track 2", "Track 2"), ("Start of track 2", "End of track 2", "Title of track 2")] {
        let mut w = drawn(demo_app(), [1440.0, 900.0]);
        focus(&mut w, field);
        press(&mut w, egui::Key::Enter);
        assert_eq!(focused(&w), Vec::<String>::new());
        press(&mut w, egui::Key::Tab);
        assert!(has_focus(&w, next), "{field}: {:?}", focused(&w));
        focus(&mut w, field);
        press(&mut w, egui::Key::Enter);
        w.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
        w.run_steps(3);
        assert!(has_focus(&w, back), "{field}: {:?}", focused(&w));
    }
}

#[test]
fn assistive_technology_can_step_the_playhead() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    w.state_mut().player.seek(41.3);
    w.get_by_label("Waveform").increment_accesskit();
    w.run_steps(3);
    playhead_at(&w, 42.3);
    w.get_by_label("Waveform").decrement_accesskit();
    w.run_steps(3);
    playhead_at(&w, 41.3);
}

#[test]
fn an_extra_modifier_is_no_plain_shortcut() {
    let mut app = demo_app();
    app.add_cut(second_track_middle(&app));
    let mut w = on_the_waveform(app);
    let middle = second_track_middle(w.state());
    w.state_mut().player.seek(middle + 0.5);
    w.state_mut().selected = Some(2);
    let state = |w: &Side| {
        let app = w.state();
        (app.cuts.len(), app.selected, app.player.position(), app.player.toggles, app.history.can_redo())
    };
    let before = state(&w);
    use egui::{Key, Modifiers};
    for (modifiers, key) in [
        (Modifiers::ALT, Key::ArrowLeft),
        (Modifiers::COMMAND, Key::ArrowRight),
        (Modifiers::ALT | Modifiers::SHIFT, Key::ArrowRight),
        (Modifiers::SHIFT, Key::ArrowDown),
        (Modifiers::ALT, Key::ArrowUp),
        (Modifiers::COMMAND, Key::M),
        (Modifiers::SHIFT, Key::M),
        (Modifiers::SHIFT, Key::Delete),
        (Modifiers::ALT, Key::Home),
        (Modifiers::SHIFT, Key::Space),
        (Modifiers::COMMAND | Modifiers::ALT, Key::Z),
        (Modifiers::ALT, Key::Escape),
    ] {
        w.key_press_modifiers(modifiers, key);
        w.run_steps(3);
        assert_eq!(state(&w), before, "{modifiers:?} {key:?}");
        assert_eq!(w.state().tool, Some(Tool::Split), "{modifiers:?} {key:?}");
    }
}

#[test]
fn fit_side_ends_at_the_right_padding_of_the_footer() {
    for width in [960.0, 1440.0] {
        let w = drawn(demo_app(), [width, 900.0]);
        let end = button(&w, "Show all").rect().right();
        assert_eq!(width - end, crate::ui::theme::space::L, "{width}");
    }
}

// ------------------------------------------------------------------ Esc under a drag

/// What a drag could change, and whether there is a step to take back.
fn draggable(w: &Side) -> impl PartialEq + std::fmt::Debug + use<> {
    let app = w.state();
    let faults: Vec<(f64, f64, f32)> = app.faults.iter().map(|f| (f.start, f.end, f.xfade_ms)).collect();
    (app.slices(), faults, app.settings.sensitivity, app.spectro_mix, app.view_start, app.history.can_undo())
}

/// A side with one fault, zoomed or not, and its history starting there.
fn to_drag(tool: Tool, close: bool) -> Side {
    let mut app = demo_app();
    app.spectro_mix = 0.0;
    app.add_fault(20.0, 21.0);
    app.history.reset(app.doc());
    app.tool = Some(tool);
    app.selected_fault = Some(0);
    if close {
        app.close_up(0);
    }
    drawn(app, [1440.0, 900.0])
}

/// Drags from `from` to `to`, presses Esc with `modifiers` and lets go: nothing has
/// changed.
#[track_caller]
fn cancels(w: &mut Side, what: &str, from: egui::Pos2, to: egui::Pos2, modifiers: egui::Modifiers) {
    let before = draggable(w);
    drag(w, from, to);
    assert_ne!(draggable(w), before, "{what}: the drag does something");
    w.key_press_modifiers(modifiers, egui::Key::Escape);
    w.run_steps(3);
    release(w, to);
    w.run_steps(12);
    assert_eq!(draggable(w), before, "{what}");
}

#[test]
fn escape_cancels_every_drag_whatever_the_modifiers() {
    use egui::{Modifiers, vec2};
    // One window for each kind: a canceled drag leaves it as it was.
    const ALL: [Modifiers; 4] = [Modifiers::SHIFT, Modifiers::COMMAND, Modifiers::ALT, Modifiers::NONE];
    let what = |name: &str, modifiers: Modifiers| format!("{name} with {modifiers:?}");

    for (name, end) in [("start flag", false), ("end flag", true)] {
        let mut w = to_drag(Tool::Split, false);
        let slice = w.state().slices()[1];
        let t = if end { slice.1 } else { slice.0 };
        let inward = vec2(if end { -6.0 } else { 6.0 }, 0.0);
        for m in ALL {
            let (from, to) = (at(&w, t, true) + inward, at(&w, t - 3.0, true) + inward);
            cancels(&mut w, &what(name, m), from, to, m);
        }
    }

    for (name, close, by) in [("bracket", false, 5.0), ("bracket in the close-up", true, 0.3)] {
        let mut w = to_drag(Tool::Repair, close);
        for m in ALL {
            let (from, to) = (at(&w, 21.0, false), at(&w, 21.0 + by, false));
            cancels(&mut w, &what(name, m), from, to, m);
        }
    }

    // Shift is down while a fault is marked.
    let mut w = to_drag(Tool::Repair, false);
    for m in ALL {
        let (from, to) = (at(&w, 50.0, false), at(&w, 60.0, false));
        let before = draggable(&w);
        w.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
        drag(&mut w, from, to);
        assert!(matches!(w.state().drag, Some(super::Drag::NewFault { .. })));
        w.key_press_modifiers(m, egui::Key::Escape);
        w.run_steps(3);
        release(&mut w, to);
        w.event(egui::Event::ModifiersChanged(Modifiers::NONE));
        w.run_steps(12);
        assert_eq!(draggable(&w), before, "{}", what("new fault", m));
    }

    // What only moves the view: the waveform and the overview bar.
    let mut w = to_drag(Tool::Repair, true);
    for m in ALL {
        let lane = w.get_by_label("Waveform").rect();
        cancels(&mut w, &what("pan", m), lane.center(), lane.center() + vec2(200.0, 0.0), m);
        let bar = w.get_by_label("Overview").rect();
        cancels(&mut w, &what("overview", m), bar.center(), egui::pos2(bar.right() - 40.0, bar.center().y), m);
    }

    for (name, slider, tool) in
        [("slider", "Sensitivity", Tool::Split), ("crossfade", "Crossfade", Tool::Repair), ("view slider", "Wave to Spectrum", Tool::Split)]
    {
        let mut w = to_drag(tool, false);
        for m in ALL {
            let r = w.get_by_label(slider).rect();
            cancels(&mut w, &what(name, m), r.center(), egui::pos2(r.right() - 4.0, r.center().y), m);
        }
    }
}

#[test]
fn keys_act_again_after_a_drag_that_was_released_or_canceled() {
    for cancel in [false, true] {
        let mut app = demo_app();
        app.spectro_mix = 0.0;
        app.add_cut(second_track_middle(&app));
        let mut w = drawn(app, [1440.0, 900.0]);
        let start = w.state().slices()[3].0;
        let (from, to) = (at(&w, start, true) + egui::vec2(6.0, 0.0), at(&w, start + 2.0, true) + egui::vec2(6.0, 0.0));
        drag(&mut w, from, to);
        if cancel {
            press(&mut w, egui::Key::Escape);
        }
        release(&mut w, to);
        let steps = w.state().history.can_undo();
        assert!(steps);
        let cuts = w.state().cuts.len();
        w.state_mut().selected = Some(2);
        press(&mut w, egui::Key::Delete);
        assert_eq!(w.state().cuts.len(), cuts - 1, "Delete, canceled: {cancel}");
        ctrl(&mut w, egui::Key::Z);
        assert_eq!(w.state().cuts.len(), cuts, "Ctrl+Z, canceled: {cancel}");
        let middle = w.state().slices()[0];
        w.state_mut().player.seek((middle.0 + middle.1) / 2.0);
        press(&mut w, egui::Key::M);
        assert_eq!(w.state().cuts.len(), cuts + 1, "M, canceled: {cancel}");
    }
}

#[test]
fn a_drag_without_a_button_holds_nothing_back() {
    // As left over by a side that arrived under a drag: no waveform saw it end.
    let mut w = drawn(app_with_a_step(), [1440.0, 900.0]);
    w.state_mut().drag = Some(super::Drag::Handle(super::Handle::Start(1)));
    let cuts = w.state().cuts.len();
    ctrl(&mut w, egui::Key::Z);
    assert_eq!(w.state().cuts.len(), cuts - 1);
}

#[test]
fn enter_or_escape_in_a_value_field_returns_to_its_slider() {
    for key in [egui::Key::Enter, egui::Key::Escape] {
        let mut w = drawn(demo_app(), [1440.0, 900.0]);
        focus(&mut w, "Sensitivity, type a value");
        press(&mut w, egui::Key::Enter);
        assert!(w.ctx.text_edit_focused(), "{key:?}");
        press(&mut w, key);
        assert!(has_focus(&w, "Sensitivity"), "{key:?}: {:?}", focused(&w));
        assert!(!w.ctx.text_edit_focused());
        assert_eq!(w.state().tool, Some(Tool::Split), "{key:?}");
        press(&mut w, egui::Key::Tab);
        assert!(has_focus(&w, "Sensitivity, type a value"), "{key:?}: {:?}", focused(&w));
    }
}

#[test]
fn open_applies_what_is_half_typed_first() {
    let dir = settings_folder("focus-open");
    // A title is in the side as it is typed; a time only once its field is left. Each is
    // the only change, so that only it can bring up the question.
    for title in [true, false] {
        let mut app = saving_app(&dir);
        app.pick_side = || Some(PathBuf::from("Picked.wav"));
        let mut w = drawn(app, [1440.0, 900.0]);
        let end = w.state().slices()[1].1;
        let (field, text) = if title { ("Title of track 2", "x".to_string()) } else { ("End of track 2", format!("{}", end - 1.0)) };
        typed_field(&w, field).click();
        w.run_steps(3);
        if !title {
            w.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        }
        typed_field(&w, field).type_text(&text);
        w.run_steps(3);
        assert_eq!(w.state().slices()[1].1, end, "not applied yet");
        // What Open… does, without the pointer: a click would leave the field first.
        let ctx = w.ctx.clone();
        w.state_mut().leave(&ctx, Leave::Pick);
        w.run_steps(5);
        if title {
            assert_eq!(w.state().titles[1], "Track 02x");
        } else {
            assert!((w.state().slices()[1].1 - (end - 1.0)).abs() < 0.01);
        }
        assert_eq!(w.state().dialog, Some(Dialog::Unsaved(Leave::Pick)), "{field}");
        assert_eq!(loading(w.state()), None, "{field}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ small windows

/// The smallest window, and the same at 150 % zoom.
const SMALL: [[f32; 2]; 2] = [[960.0, 600.0], [640.0, 400.0]];
/// The test window has a margin of 8 points around it that the program has not.
const EDGE_PAD: f32 = 8.0;

/// 120 characters without a space.
fn long_word() -> String {
    "Donaudampfschifffahrtsgesellschaftskapitänsmützenhalterung".repeat(3).chars().take(120).collect()
}

/// `app` as a file of this name, which is never read or written.
fn as_file(app: &mut SlicerApp, stem: &str) {
    let mut a = audio::demo();
    a.name = format!("{stem}.flac");
    a.path = Some(std::env::temp_dir().join("vinyl-slicer-no-such-folder").join(&a.name));
    app.audio = Some(Arc::new(a));
}

/// A side with a very long file name, 25 tracks with a long title and umlauts, a
/// release with long names, 40 faults and everything unsaved.
fn crowded_app() -> SlicerApp {
    let mut app = demo_app();
    as_file(&mut app, &long_word());
    app.mark_saved();
    let (start, step) = (app.side_start, (app.side_end - app.side_start) / 25.0);
    app.cuts = (1..25).map(|i| start + step * f64::from(i)).map(|t| super::Cut { pos: t, pause: None, confidence: 0.4, manual: false }).collect();
    app.titles = (0..25).map(super::save::placeholder).collect();
    let mut release = super::titles::demo_release(&[25]);
    release.json["title"] = long_word().into();
    release.json["artists"][0]["name"] = "Björn Öhlschläger und die Überflüssigen".into();
    release.json["labels"][0]["name"] = long_word().into();
    release.json["tracklist"][0]["title"] = long_word().into();
    release.json["tracklist"][1]["title"] = "Über den Wölken, früh um fünf".into();
    app.set_release(release);
    app.faults = (0..40).map(|i| faults::Fault::manual(f64::from(i) * 4.0 + 1.0, f64::from(i) * 4.0 + 1.2)).collect();
    app.selected = Some(0);
    app.selected_fault = Some(0);
    app
}

/// Every painted text with its place and the rectangle it is clipped to.
fn texts(w: &Side) -> Vec<(Arc<egui::Galley>, egui::Rect, egui::Rect)> {
    fn add(s: &egui::Shape, clip: egui::Rect, into: &mut Vec<(Arc<egui::Galley>, egui::Rect, egui::Rect)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| add(s, clip, into)),
            egui::Shape::Text(t) => into.push((t.galley.clone(), t.galley.rect.translate(t.pos.to_vec2()), clip)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    w.output().shapes.iter().for_each(|c| add(&c.shape, c.clip_rect, &mut out));
    out
}

/// The characters of a text that are painted.
fn glyphs(galley: &egui::Galley) -> String {
    galley.rows.iter().flat_map(|r| r.glyphs.iter().map(|g| g.chr)).collect()
}

/// No text is cut off at the side without an `…`, and none is an `…` alone. The
/// waveform clips its flags and labels at its edges on purpose.
#[track_caller]
fn texts_are_whole(w: &Side, what: &str) {
    let wave = w.query_by_label("Waveform").map(|n| n.rect().expand(16.0));
    for (galley, at, clip) in texts(w) {
        let shown = at.intersect(clip);
        if !shown.is_positive() || wave.is_some_and(|a| a.contains(at.center())) || galley.text().is_empty() {
            continue;
        }
        assert!(at.left() >= clip.left() - 1.0 && at.right() <= clip.right() + 1.0, "{what}: {:?} cut off, {at:?} in {clip:?}", galley.text());
        assert!(!galley.elided || glyphs(&galley).chars().any(|c| c != '…'), "{what}: only … of {:?}", galley.text());
    }
}

/// Every control is inside the window sideways; one above or below what shows lies in
/// the panel or the table, which scroll.
#[track_caller]
fn controls_are_inside(w: &Side, size: [f32; 2], what: &str) {
    use egui::accesskit::Role;
    let roles = [Role::Button, Role::CheckBox, Role::Slider, Role::TextInput, Role::ComboBox, Role::ProgressIndicator];
    let bottom = size[1] - EDGE_PAD - 36.0;
    let table_top = w.get_by_label("Play track").rect().top();
    for n in w.root().children_recursive() {
        let node = n.accesskit_node();
        if !roles.contains(&node.role()) || node.is_hidden() || node.label().as_deref() == Some("Waveform") {
            continue;
        }
        let r = n.rect();
        assert!(r.left() >= 0.0 && r.right() <= size[0], "{what}: {:?} {r:?}", node.label());
        let in_panel = r.left() >= size[0] - 328.0 && r.right() <= size[0] - 48.0;
        let in_table = r.right() <= size[0] - 328.0 && r.top() >= table_top;
        // The footer is below the panel and the table.
        let in_footer = r.top() >= bottom;
        if r.bottom() > size[1] - EDGE_PAD || (r.bottom() > bottom && !in_footer) {
            assert!(in_panel || in_table, "{what}: {:?} {r:?}", node.label());
        }
    }
}

/// The app of a window, to draw it in another one: a side is slow to analyse.
fn taken(mut w: Side) -> SlicerApp {
    std::mem::replace(w.state_mut(), SlicerApp::fresh(None))
}

#[test]
fn everything_stays_inside_at_960_by_600() {
    let mut app = crowded_app();
    for size in SMALL {
        for (tool, action) in [(Tool::Split, Some("Split again")), (Tool::Repair, Some("Find skips")), (Tool::Titles, Some("Load release")), (Tool::Info, None)] {
            app.tool = Some(tool);
            let w = drawn(app, size);
            let what = format!("{tool:?} at {size:?}");
            controls_are_inside(&w, size, &what);
            texts_are_whole(&w, &what);
            let fixed = ["Open…", "Play", "Undo", "Redo", "Settings", "Save cut list", "Save options", "Export…", "Wave", "Spectrum", "Zoom in", "Show all", "Output level", "Clip", "Play track", "Join with previous"];
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
            let rects: Vec<_> = fixed.iter().copied().chain(action).map(|n| (n, w.get_by_role_and_label(if n == "Output level" { egui::accesskit::Role::ProgressIndicator } else { egui::accesskit::Role::Button }, n).rect())).collect();
            for (i, (name, r)) in rects.iter().enumerate() {
                assert!(window.contains_rect(*r), "{what}: {name} {r:?}");
                for (other, o) in &rects[i + 1..] {
                    assert!(!r.shrink(0.5).intersects(o.shrink(0.5)), "{what}: {name} {r:?} over {other} {o:?}");
                }
            }
            // The footer's words stand beside its controls, not over them.
            let state = texts(&w).into_iter().find(|t| t.0.text().starts_with("Unsaved")).unwrap_or_else(|| panic!("{what}: no save state")).1;
            for (name, r) in &rects {
                assert!(!state.shrink(0.5).intersects(r.shrink(0.5)), "{what}: {state:?} over {name} {r:?}");
            }
            // The long names are cut with `…`.
            let start: String = long_word().chars().take(12).collect();
            let cut = texts(&w).iter().filter(|(g, ..)| g.text().contains(&start) && g.elided).count();
            assert!(cut >= 1, "{what}: no long name is cut");
            app = taken(w);
        }
    }
}

/// The height of the track table: from the waveform's lower margin to the footer.
fn table_height(w: &Side, height: f32) -> f32 {
    let margin = if height < 500.0 { 2.0 } else { 10.0 };
    height - EDGE_PAD - 36.0 - (w.get_by_label("Waveform").rect().bottom() + margin)
}

#[test]
fn a_low_window_has_a_low_table() {
    for (height, table) in [(759.0, 180.0), (760.0, 244.0), (500.0, 180.0)] {
        let w = drawn(demo_app(), [1440.0, height]);
        let shown = table_height(&w, height);
        assert!((shown - table).abs() < 1.5, "{height}: {shown}");
    }
}

#[test]
fn the_waveform_stays_usable_at_150_percent() {
    // 640 by 400 inside the margin of the test window.
    let size = [640.0 + 2.0 * EDGE_PAD, 400.0 + 2.0 * EDGE_PAD];
    let mut app = crowded_app();
    for tool in [Some(Tool::Split), Some(Tool::Repair), Some(Tool::Titles), Some(Tool::Info), None] {
        app.tool = tool;
        let w = drawn(app, size);
        // The stop covers the flags, 22 high, and the wave below them.
        let wave = w.get_by_label("Waveform").rect().height() - 22.0;
        assert!(wave >= 120.0, "{tool:?}: {wave}");
        // The head of the table and two whole rows.
        let bottom = size[1] - EDGE_PAD - 36.0;
        for n in [1, 2] {
            let r = w.get_by_label(&format!("Track {n}")).rect();
            assert!(r.bottom() <= bottom + 0.5, "{tool:?}: row {n} {r:?}");
        }
        assert!(w.get_by_label("Track 3").rect().bottom() > bottom - 1.0, "{tool:?}: it scrolls");
        app = taken(w);
    }
}

/// The name in the top bar, as painted there.
fn top_name(w: &Side, name: &str) -> Option<String> {
    texts(w).into_iter().find(|(g, at, _)| g.text() == name && at.center().y < 44.0 + EDGE_PAD).map(|(g, ..)| glyphs(&g))
}

#[test]
fn the_side_name_is_never_only_dots() {
    let mut app = demo_app();
    as_file(&mut app, &long_word());
    let name = app.audio.as_ref().unwrap().name.clone();
    for (size, exporting) in [[1440.0, 900.0], [960.0, 600.0], [720.0, 450.0], [656.0, 416.0], [640.0, 400.0]].into_iter().flat_map(|s| [(s, false), (s, true)]) {
        app.export_job = exporting.then(|| Arc::new(Mutex::new(ExportStatus { done: 1, total: 5, ..Default::default() })));
        let w = drawn(app, size);
        texts_are_whole(&w, &format!("{size:?} {exporting}"));
        if let Some(shown) = top_name(&w, &name) {
            assert!(shown.chars().filter(|c| *c != '…').count() >= 8, "{size:?} {exporting}: {shown}");
        }
        // At 150 % there is room for it while nothing is exported.
        if !exporting {
            assert!(top_name(&w, &name).is_some(), "{size:?}: left out");
        }
        app = taken(w);
    }
}

#[test]
fn file_info_names_the_side() {
    let mut app = demo_app();
    as_file(&mut app, "Björn Öhlschläger - Überall - Side A");
    app.tool = Some(Tool::Info);
    let w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("File").is_some());
    assert!(texts(&w).iter().any(|(g, at, _)| g.text() == "Björn Öhlschläger - Überall - Side A.flac" && at.center().y > 80.0));
}

/// The top edge of the rows of the table, while it is scrolled to its start.
fn rows_top(w: &Side) -> f32 {
    w.get_by_label("Track 1").rect().top()
}

/// Row `n` is whole, and no row is cut through under the head of the table.
#[track_caller]
fn row_is_whole(w: &Side, n: usize, top: f32) {
    let bottom = w.ctx.content_rect().height() - EDGE_PAD - 36.0;
    let r = w.get_by_label(&format!("Track {n}")).rect();
    assert!(r.top() >= top - 0.5 && r.bottom() <= bottom + 0.5, "row {n}: {r:?} in {top}..{bottom}");
}

fn wheel(w: &mut Side, at: egui::Pos2, dy: f32) {
    w.hover_at(at);
    w.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, dy), modifiers: egui::Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
    w.run_steps(20);
}

#[test]
fn selecting_a_track_by_key_or_click_shows_its_row_whole() {
    let mut app = crowded_app();
    for size in [[960.0, 600.0], [656.0, 416.0], [1440.0, 900.0]] {
        app.selected = None;
        let mut w = drawn(app, size);
        let top = rows_top(&w);
        // By key, down to the last track.
        for _ in 0..25 {
            w.key_press(egui::Key::ArrowDown);
            w.run_steps(2);
        }
        w.run_steps(20);
        assert_eq!(w.state().selected, Some(24));
        row_is_whole(&w, 25, top);
        // No row is cut through under the head, and the last one stays off the footer.
        for n in 1..=25 {
            let r = w.get_by_label(&format!("Track {n}")).rect();
            assert!(!(r.top() < top - 0.5 && r.bottom() > top + 0.5), "{size:?}: row {n} cut: {r:?} at {top}");
        }
        // Scrolled by part of a row, then the cut row is clicked.
        let row = w.get_by_label("Track 25").rect();
        wheel(&mut w, row.center(), 14.0);
        let n = (1..=25).find(|n| w.get_by_label(&format!("Track {n}")).rect().bottom() > top + 6.0).unwrap();
        let r = w.get_by_label(&format!("Track {n}")).rect();
        assert!(r.top() < top - 0.5, "{size:?}: row {n} is not cut: {r:?} at {top}");
        click(&mut w, egui::pos2(r.left() + 10.0, r.bottom() - 3.0), egui::PointerButton::Primary);
        w.run_steps(20);
        assert_eq!(w.state().selected, Some(n - 1), "{size:?}");
        row_is_whole(&w, n, top);
        app = taken(w);
    }
}

#[test]
fn a_narrow_window_drops_the_format() {
    const FORMAT: &str = "44.1 kHz, 16-bit, stereo";
    for (width, wide) in [(1199.0, false), (1200.0, true)] {
        let mut app = demo_app();
        app.export_job = Some(Arc::new(Mutex::new(ExportStatus { done: 1, total: 5, ..Default::default() })));
        let w = drawn(app, [width, 900.0]);
        assert_eq!(texts(&w).iter().any(|t| t.0.text() == FORMAT), wide, "{width}");
        assert!(w.query_by_label("Exporting 2 of 5").is_some(), "{width}");
        let bars = w.query_all_by_role(egui::accesskit::Role::ProgressIndicator).filter(|n| n.accesskit_node().label().as_deref() != Some("Output level")).count();
        assert_eq!(bars, usize::from(wide), "{width}");
    }
}

#[test]
fn check_start_becomes_an_icon() {
    // A waveform area just below and just above 800 points.
    for (width, words) in [(1142.0, false), (1146.0, true)] {
        let mut app = demo_app();
        app.cuts[1].confidence = 0.4;
        let w = drawn(app, [width, 900.0]);
        assert_eq!(texts(&w).iter().any(|t| t.0.text() == "Check start"), words, "{width}");
        let name = w.get_by_label("Check start of track 3").accesskit_node().label().unwrap();
        assert!(name.starts_with("Check start"), "{name}");
    }
}

#[test]
fn a_footer_list_without_room_becomes_one_word_with_the_list_as_tooltip() {
    let mut app = demo_app();
    as_file(&mut app, "Side A");
    app.mark_saved();
    app.titles[0] = "Über den Wölken".into();
    app.add_cut(41.3);
    app.faults = vec![faults::Fault::manual(60.0, 61.0)];
    let mut w = drawn(app, [640.0, 400.0]);
    assert!(texts(&w).iter().any(|t| t.0.text() == "Unsaved"));
    w.hover_at(texts(&w).iter().find(|t| t.0.text() == "Unsaved").unwrap().1.center());
    w.run_steps(20);
    assert!(texts(&w).iter().any(|t| t.0.text() == "Unsaved: tracks, titles, faults"));
}

// ------------------------------------------------------------------ dialogs and menus in a low window

#[test]
fn dialogs_keep_their_buttons_in_a_low_window() {
    let many: Vec<String> = (0..40).map(|i| format!("{} {i}.cue", long_word())).collect();
    let mut app = released_app();
    app.updates.found = Some(super::updates::demo_found());
    app.out_dir = Some(std::env::temp_dir().join(long_word()));
    app.ffmpeg = Some(std::env::temp_dir().join(long_word()));
    for size in SMALL {
        for (dialog, buttons, last) in [
            (Dialog::Export, ["Cancel", "Export"], Some("Album folder")),
            (Dialog::Settings, ["Cancel", "Save settings"], Some("Show")),
            (Dialog::Replace { files: many.clone(), then: super::save::Then::Save(None) }, ["Cancel", "Replace"], None),
            (Dialog::Unsaved(Leave::Close), ["Don't save", "Save"], None),
            (Dialog::CancelExport, ["Keep exporting", "Cancel export"], None),
        ] {
            let what = format!("{dialog:?} at {size:?}");
            app.dialog = Some(dialog);
            let mut w = drawn(app, size);
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
            // The buttons of the dialog are the lowest of their name.
            let find = |w: &Side, name: &str| {
                w.query_all_by_role_and_label(egui::accesskit::Role::Button, name).map(|n| n.rect()).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap_or_else(|| panic!("{what}: {name}"))
            };
            for name in buttons {
                assert!(window.contains_rect(find(&w, name)), "{what}: {name} {:?}", find(&w, name));
            }
            if let Some(last) = last {
                let row = find(&w, buttons[1]);
                wheel(&mut w, egui::pos2(size[0] / 2.0, size[1] / 2.0), -4000.0);
                assert_eq!(find(&w, buttons[1]), row, "{what}: the buttons stay");
                let r = w.query_all_by_label_contains(last).last().unwrap_or_else(|| panic!("{what}: {last}")).rect();
                assert!(r.bottom() <= row.top() && window.contains_rect(r), "{what}: {last} {r:?} / {row:?}");
            }
            app = taken(w);
        }
    }
}

#[test]
fn menus_and_drop_downs_stay_inside_the_window() {
    let mut app = demo_app();
    as_file(&mut app, "Side A");
    app.tool = Some(Tool::Titles);
    app.set_release(super::titles::demo_release(&[5, 4, 4, 4, 4, 4]));
    for size in SMALL {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        let mut w = drawn(app, size);
        button(&w, "Save options").click();
        w.run_steps(4);
        for name in ["CUE sheet", "RX marker list", "LosslessCut project", "Fault list"] {
            let r = w.get_by_label(name).rect();
            assert!(window.contains_rect(r), "{name} at {size:?}: {r:?}");
        }

        let mut w = drawn(taken(w), size);
        let list = |w: &Side| w.get_by_role(egui::accesskit::Role::ComboBox).rect();
        // At the lower edge of what scrolls, where a list has the least room below.
        let edge = button(&w, "Load release").rect().top() - 20.0;
        let below = list(&w).bottom() - edge;
        if below > 0.0 {
            wheel(&mut w, egui::pos2(size[0] - 150.0, 150.0), -below);
        }
        assert!(list(&w).bottom() <= edge + 1.0, "{size:?}: {:?}", list(&w));
        w.get_by_role(egui::accesskit::Role::ComboBox).click();
        w.run_steps(6);
        // The list scrolls inside itself: its first choices show, all within the window.
        for name in ["A, 5 tracks", "B, 4 tracks", "C, 4 tracks"] {
            let r = w.get_by_label(name).rect();
            assert!(window.contains_rect(r), "{name} at {size:?}: {r:?}");
        }
        texts_are_whole(&w, "drop-down");
        app = taken(w);
    }
}

// ------------------------------------------------------------------ a drag and another side

fn arrive_under_a_drag(w: &mut Side) -> Vec<(f64, f64)> {
    let a = audio::demo();
    let spectro = Spectro::build(&a);
    w.state_mut().set_loaded(Loaded { peaks: Peaks::build(&a), analysis: detect::analyse(&a), spectro, audio: a });
    w.run_steps(2);
    w.state().slices()
}

#[test]
fn a_flag_drag_is_over_when_another_side_loads() {
    let mut w = side();
    let start = w.state().slices()[1].0;
    let from = at(&w, start, true) + egui::vec2(3.0, 0.0);
    drag(&mut w, from, from + egui::vec2(30.0, 0.0));
    assert!(w.state().slices()[1].0 > start, "dragging");
    let loaded = arrive_under_a_drag(&mut w);
    assert!(w.state().drag.is_none());
    w.hover_at(from + egui::vec2(60.0, 0.0));
    w.run_steps(2);
    release(&mut w, from + egui::vec2(60.0, 0.0));
    assert_eq!(w.state().slices(), loaded);
    assert!(!w.state().history.can_undo() && !w.state().edited);
}

#[test]
fn a_new_fault_drag_is_over_when_another_side_loads() {
    let mut w = side();
    let (from, to) = (at(&w, 50.0, false), at(&w, 55.0, false));
    w.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    drag(&mut w, from, to);
    assert!(matches!(w.state().drag, Some(super::Drag::NewFault { .. })), "dragging");
    arrive_under_a_drag(&mut w);
    release(&mut w, to);
    assert!(w.state().faults.is_empty());
    assert!(!w.state().history.can_undo());
}

// ------------------------------------------------------------------ review pictures

#[test]
fn the_pictures_of_panels_and_dialogs_show_a_filled_in_side() {
    for (state, tool, dialog) in [
        ("titles", Tool::Titles, None),
        ("info", Tool::Info, None),
        ("export-dialog", Tool::Split, Some(Dialog::Export)),
        ("settings", Tool::Split, Some(Dialog::Settings)),
        ("unsaved", Tool::Split, Some(Dialog::Unsaved(Leave::Close))),
    ] {
        let mut app = SlicerApp::fresh(Some(PathBuf::from("never-written.png")));
        app.show_states(state);
        assert_eq!((app.tool, &app.dialog), (Some(tool), &dialog), "{state}");
        let name = &app.audio.as_ref().unwrap().name;
        assert!(name.ends_with("Harbour Lights - Side A.flac"), "{state}: {name}");
        assert_eq!(app.titles[0], "Lantern Quay", "{state}");
        assert_eq!(app.slices().len(), 5, "{state}");
        assert!(app.discogs.as_ref().is_some_and(|d| d.side.as_deref() == Some("A")), "{state}");
        assert!(app.token.is_none(), "{state}");
        // As after `Load release`, whose titles are not written yet.
        match state {
            "titles" => assert_eq!(app.unsaved(), ["titles"], "{state}"),
            "unsaved" => assert!(!app.unsaved().is_empty(), "{state}"),
            _ => assert!(app.unsaved().is_empty(), "{state}: {:?}", app.unsaved()),
        }
    }
}

/// The thin bars of what scrolls, as painted with the pointer nowhere near.
fn scroll_bars(w: &Side) -> Vec<egui::Rect> {
    let width = w.ctx.global_style().spacing.scroll.floating_width;
    shapes(w)
        .into_iter()
        .filter_map(|s| match s {
            egui::Shape::Rect(r) if (r.rect.width() - width).abs() < 0.1 && r.rect.height() >= 12.0 && r.fill.a() > 0 => Some(r.rect),
            _ => None,
        })
        .collect()
}

#[test]
fn a_dialog_and_a_panel_that_overflow_show_their_scrollbar() {
    for (size, overflows) in [([640.0, 400.0], true), ([1440.0, 2000.0], false)] {
        let mut app = demo_app();
        app.tool = Some(Tool::Split);
        let w = drawn(app, size);
        // The panel ends where the strip of the tools begins.
        let edge = size[0] - EDGE_PAD - 48.0;
        let panel = scroll_bars(&w).iter().any(|r| r.right() <= edge + 8.0 && r.right() > edge - 12.0);
        assert_eq!(panel, overflows, "panel at {size:?}: {:?}", scroll_bars(&w));

        let mut app = taken(w);
        app.dialog = Some(Dialog::Settings);
        let w = drawn(app, size);
        let save = w.get_by_label("Save settings").rect();
        let dialog = scroll_bars(&w).iter().any(|r| (r.right() - save.right()).abs() < 12.0 && r.bottom() <= save.top() + 0.5);
        assert_eq!(dialog, overflows, "dialog at {size:?}: {save:?}, {:?}", scroll_bars(&w));
        // It stands beside what it scrolls, not on it.
        if overflows {
            let button = w.get_by_label("Check now").rect();
            let bar = scroll_bars(&w).into_iter().find(|r| (r.right() - save.right()).abs() < 12.0 && r.bottom() <= save.top() + 0.5).unwrap();
            assert!(button.right() <= bar.left() + 0.5, "{button:?} under {bar:?}");
        }
    }
}

/// The window of `app` with frames short enough for two clicks to be a double-click.
fn quick(app: SlicerApp, size: [f32; 2]) -> Side {
    let mut app = app;
    app.spectro_mix = 0.0;
    let mut w = Harness::builder()
        .with_size(size)
        .with_step_dt(0.05)
        .with_context_setup(crate::ui::theme::apply)
        .build_ui_state(|ui, app: &mut SlicerApp| app.draw(ui), app);
    w.run_steps(4);
    w
}

#[test]
fn a_double_click_on_a_half_visible_row_stays_with_that_row() {
    // At the number, which belongs to the row, and in the title field on it.
    for x in [12.0, 120.0] {
        let mut w = quick(crowded_app(), [960.0, 600.0]);
        let top = rows_top(&w);
        let row_h = w.get_by_label("Track 1").rect().height();
        // Scrolled half a row: the row at the lower edge shows its upper half only.
        let bottom = w.ctx.content_rect().height() - EDGE_PAD - 36.0;
        let rows = ((bottom - top) / row_h).floor();
        let (n, bottom) = (rows as usize + 1, top + rows * row_h);
        wheel(&mut w, egui::pos2(200.0, top + 40.0), -row_h / 2.0);
        let r = w.get_by_label(&format!("Track {n}")).rect();
        assert!(r.top() < bottom && r.bottom() > bottom + 4.0, "row {n} is half visible: {r:?} at {bottom}");
        // Near the lower edge of what shows of it.
        let at = egui::pos2(r.left() + x, bottom - 3.0);
        click(&mut w, at, egui::PointerButton::Primary);
        w.run_steps(2);
        press_release(&mut w, at, egui::PointerButton::Primary);
        w.run_steps(20);
        assert_eq!(w.state().selected, Some(n - 1), "at {x}");
        if x < 20.0 {
            let (s, e) = w.state().slices()[n - 1];
            let app = w.state();
            assert!(app.view_start <= s && app.view_start + app.view_len >= e && app.view_len < 2.0 * (e - s), "zoomed to row {n}");
        }
        // The row comes into view once no second click can follow.
        row_is_whole(&w, n, top);
    }
}

#[test]
fn a_window_that_gets_lower_keeps_the_selected_row_in_view() {
    let mut w = drawn(crowded_app(), [1440.0, 900.0]);
    let top = rows_top(&w);
    let row_h = w.get_by_label("Track 1").rect().height();
    let bottom = w.ctx.content_rect().height() - EDGE_PAD - 36.0;
    // The lowest whole row of the high window.
    let n = ((bottom - top + 0.5) / row_h).floor() as usize;
    w.state_mut().select_track(Some(n - 1), false);
    w.run_steps(20);
    let start = w.state().view_start;
    // Where the rows begin in an unscrolled window of that height.
    let top_at = |height: f32| rows_top(&drawn(crowded_app(), [1440.0, height]));
    for height in [700.0, 480.0] {
        w.set_size(egui::vec2(1440.0, height));
        w.run_steps(20);
        row_is_whole(&w, n, top_at(height));
    }
    assert_eq!(w.state().view_start, start, "only the table moves");

    // A row that was scrolled away stays away.
    w.set_size(egui::vec2(1440.0, 900.0));
    w.run_steps(20);
    wheel(&mut w, egui::pos2(200.0, top + 40.0), -3000.0);
    let last = w.get_by_label("Track 25").rect().top() - top;
    w.set_size(egui::vec2(1440.0, 700.0));
    w.run_steps(20);
    // What is shown begins with the same row as before.
    let now = w.get_by_label("Track 25").rect().top() - top_at(700.0);
    assert!((now - last).abs() < 0.5, "the table moved: {last} to {now}");
}

#[test]
fn a_side_name_that_is_left_out_keeps_its_tooltip() {
    let mut app = demo_app();
    as_file(&mut app, &long_word());
    let name = app.audio.as_ref().unwrap().name.clone();
    app.export_job = Some(Arc::new(Mutex::new(ExportStatus { done: 1, total: 5, ..Default::default() })));
    let mut left_out = 0;
    for size in [[720.0, 450.0], [656.0, 416.0], [640.0, 400.0]] {
        let mut w = drawn(app, size);
        if top_name(&w, &name).is_none() && w.query_by_label(&name).is_some() {
            left_out += 1;
            hover(&mut w, &name);
            assert!(texts(&w).iter().any(|(g, ..)| g.text() == name), "{size:?}: no tooltip");
        }
        app = taken(w);
    }
    assert!(left_out > 0, "no size leaves the name out");
}

#[test]
fn the_empty_start_stays_inside_at_640_by_400() {
    let size = [640.0, 400.0];
    let w = drawn(SlicerApp::fresh(None), size);
    texts_are_whole(&w, "no file");
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
    for name in ["Open…", "Open recording…", "Try demo recording", "Play", "Settings", "Save cut list", "Export…", "Wave", "Zoom in"] {
        let r = w.get_by_role_and_label(egui::accesskit::Role::Button, name).rect();
        assert!(window.contains_rect(r), "{name}: {r:?}");
    }
    assert!(w.query_by_label("Drop a vinyl recording here").is_some());
}

#[test]
fn a_problem_bar_fits_at_640_by_400() {
    let size = [640.0 + 2.0 * EDGE_PAD, 400.0 + 2.0 * EDGE_PAD];
    let mut app = crowded_app();
    app.tool = Some(Tool::Split);
    app.report(About::Open, format!("Can't open {}.opus", long_word()), "This format needs ffmpeg, a free helper program.");
    let w = drawn(app, size);
    controls_are_inside(&w, size, "problem");
    texts_are_whole(&w, "problem");
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
    let close = w.get_by_label("Dismiss").rect();
    assert!(window.contains_rect(close), "{close:?}");
    let wave = w.get_by_label("Waveform").rect().height() - 22.0;
    assert!(wave >= 60.0, "{wave}");
    let bottom = size[1] - EDGE_PAD - 36.0;
    assert!(w.get_by_label("Track 1").rect().bottom() <= bottom + 0.5);
}

/// Where the table's scroll handle is, in a window `width` wide.
fn table_handle(w: &Side, width: f32) -> egui::Pos2 {
    let top = rows_top(w);
    let at = |r: &egui::Rect| r.right() < width - 328.0 && r.top() >= top - 1.0;
    scroll_bars(w).into_iter().find(at).expect("the table's scrollbar").center()
}

/// Drags the table's handle 40 down and `left` aside; how far the rows moved.
fn drag_the_table_bar(w: &mut Side, left: f32) -> f32 {
    let from = table_handle(w, 960.0);
    let before = w.get_by_label("Track 1").rect().top();
    let to = from + egui::vec2(-left, 40.0);
    drag(w, from, to);
    w.run_steps(20);
    let moved = before - w.get_by_label("Track 1").rect().top();
    release(w, to);
    w.run_steps(20);
    moved
}

#[test]
fn the_table_bar_is_dragged_wherever_the_pointer_drifts() {
    let straight = drag_the_table_bar(&mut drawn(crowded_app(), [960.0, 600.0]), 0.0);
    assert!(straight > 100.0, "straight down: {straight}");
    let drifting = drag_the_table_bar(&mut drawn(crowded_app(), [960.0, 600.0]), 60.0);
    assert!((drifting - straight).abs() < 1.0, "drifting left: {drifting}, straight: {straight}");

    // Also right after a click on a row, while its second click could still come.
    let mut w = quick(crowded_app(), [960.0, 600.0]);
    let r = w.get_by_label("Track 2").rect();
    click(&mut w, egui::pos2(r.left() + 12.0, r.center().y), egui::PointerButton::Primary);
    let from = table_handle(&w, 960.0);
    let before = w.get_by_label("Track 1").rect().top();
    w.hover_at(from);
    w.drag_at(from);
    w.step();
    w.hover_at(from + egui::vec2(0.0, 40.0));
    w.run_steps(2);
    let moved = before - w.get_by_label("Track 1").rect().top();
    assert!(moved > 100.0, "right after a click: {moved}");
}

#[test]
fn the_wheel_scrolls_right_after_a_click_on_a_row() {
    let mut w = quick(crowded_app(), [960.0, 600.0]);
    let r = w.get_by_label("Track 2").rect();
    let at = egui::pos2(r.left() + 12.0, r.center().y);
    let before = w.get_by_label("Track 1").rect().top();
    click(&mut w, at, egui::PointerButton::Primary);
    wheel(&mut w, at, -100.0);
    let moved = before - w.get_by_label("Track 1").rect().top();
    assert!((moved - 100.0).abs() < 1.0, "{moved}");
}

#[test]
fn both_lines_of_a_long_problem_leave_the_waveform() {
    let fix = format!("{}. Try another file.", "the decoder found something it cannot read; ".repeat(8));
    assert!(fix.len() > 358);
    for (inner, lines) in [([640.0, 400.0], 1), ([960.0, 600.0], 2)] {
        let size = [inner[0] + 2.0 * EDGE_PAD, inner[1] + 2.0 * EDGE_PAD];
        let mut app = crowded_app();
        app.tool = Some(Tool::Split);
        app.report(About::Open, format!("Can't open {}.opus", long_word()), fix.clone());
        let mut w = drawn(app, size);
        controls_are_inside(&w, size, "long problem");
        texts_are_whole(&w, "long problem");
        let wave = w.get_by_label("Waveform").rect().height() - 22.0;
        assert!(wave >= 60.0, "{inner:?}: {wave}");
        let (rows, at) = texts(&w).into_iter().find(|t| t.0.text() == fix).map(|t| (t.0.rows.len(), t.1)).expect("the second line");
        assert_eq!(rows, lines, "{inner:?}");
        // The whole of it on hover.
        w.hover_at(at.left_center() + egui::vec2(20.0, 0.0));
        w.run_steps(8);
        assert!(texts(&w).iter().any(|(g, ..)| g.text() == fix && !g.elided), "{inner:?}: no tooltip");
    }
}

/// One frame of a finger on the screen, as the window system reports it.
fn finger(w: &mut Side, phase: egui::TouchPhase, pos: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let events = &mut w.input_mut().events;
    events.push(egui::Event::Touch { device_id: egui::TouchDeviceId(0), id: egui::TouchId(1), phase, pos, force: None });
    events.push(egui::Event::PointerMoved(pos));
    match phase {
        egui::TouchPhase::Start => events.push(button(true)),
        egui::TouchPhase::Move => {}
        _ => events.extend([button(false), egui::Event::PointerGone]),
    }
    w.step();
}

#[test]
fn a_finger_scrolls_the_table_by_its_rows() {
    let mut w = quick(crowded_app(), [960.0, 600.0]);
    let r = w.get_by_label("Track 3").rect();
    let from = egui::pos2(r.left() + 12.0, r.center().y);
    let top = |w: &Side| w.get_by_label("Track 1").rect().top();
    let before = top(&w);
    // The screen is known to take touch from the first one on: a tap beside everything.
    finger(&mut w, egui::TouchPhase::Start, egui::pos2(300.0, 6.0));
    finger(&mut w, egui::TouchPhase::End, egui::pos2(300.0, 6.0));
    w.run_steps(20);
    finger(&mut w, egui::TouchPhase::Start, from);
    for k in 1..=6 {
        finger(&mut w, egui::TouchPhase::Move, from - egui::vec2(0.0, 20.0 * k as f32));
    }
    w.run_steps(2);
    let dragged = before - top(&w);
    assert!(dragged > 80.0, "while the finger moves: {dragged}");
    finger(&mut w, egui::TouchPhase::End, from - egui::vec2(0.0, 120.0));
    w.run_steps(20);
    let after = before - top(&w);
    assert!(after >= dragged, "after lifting: {after}, before {dragged}");
}

/// The window as the program has it, without the margin of the test window, so that the
/// height the layout asks for is the height it gets.
fn as_the_program(app: SlicerApp, size: [f32; 2]) -> Side {
    let mut app = app;
    app.spectro_mix = 0.0;
    let mut w = Harness::builder().with_size(size).with_context_setup(crate::ui::theme::apply).build_ui_state(
        |ui, app: &mut SlicerApp| {
            let all = ui.ctx().content_rect();
            app.draw(&mut ui.new_child(egui::UiBuilder::new().max_rect(all)));
        },
        app,
    );
    w.run_steps(4);
    w
}

#[test]
fn two_long_lines_of_a_problem_leave_the_waveform_at_every_height() {
    let fix = format!("{}. Try another file.", "the decoder found something it cannot read; ".repeat(8));
    let mut app = crowded_app();
    app.tool = Some(Tool::Split);
    app.report(About::Open, format!("Can't open {}.opus", long_word()), fix);
    let mut low = Vec::new();
    for width in [640.0, 800.0, 960.0] {
        // 501 too: a zoom gives heights between the steps.
        for height in (400..=620).step_by(20).chain([501]) {
            let w = as_the_program(app, [width, height as f32]);
            let wave = w.get_by_label("Waveform").rect().height() - 22.0;
            if wave < 60.0 {
                low.push((width, height, wave));
            }
            app = taken(w);
        }
    }
    assert!(low.is_empty(), "(width, height, wave): {low:?}");
}

// ------------------------------------------------------------------ the history after a drag

/// Moves the start flag of track 2 by 2 s with the pointer.
fn drag_second_start(w: &mut Side) {
    let start = w.state().slices()[1].0;
    let grab = egui::vec2(6.0, 0.0);
    let (from, to) = (at(w, start, true) + grab, at(w, start + 2.0, true) + grab);
    drag(w, from, to);
    release(w, to);
}

#[test]
fn a_dragged_cut_stays_set_by_hand_after_undo_and_redo() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    assert!(!w.state().edited);
    drag_second_start(&mut w);
    let dragged = w.state().slices();
    assert!(w.state().edited);
    ctrl(&mut w, egui::Key::Z);
    assert!(!w.state().edited, "as detected");
    ctrl(&mut w, egui::Key::Y);
    assert!(w.state().edited, "set by hand again");
    assert_eq!(w.state().slices(), dragged);
    slide(&mut w, "Shortest pause", &[0.5, 0.9]);
    assert_eq!(w.state().slices(), dragged, "a slider does not replace it");
    assert!(w.query_by_label(NOTE).is_some());
    assert!(!disabled(&w, "Split again"));
}

#[test]
fn escape_in_a_second_drag_keeps_the_first_as_set_by_hand() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    drag_second_start(&mut w);
    let dragged = w.state().slices();
    let start = dragged[2].0;
    let grab = egui::vec2(6.0, 0.0);
    let (from, to) = (at(&w, start, true) + grab, at(&w, start + 2.0, true) + grab);
    drag(&mut w, from, to);
    press(&mut w, egui::Key::Escape);
    release(&mut w, to);
    assert!(w.state().edited);
    slide(&mut w, "Shortest pause", &[0.5, 0.9]);
    assert_eq!(w.state().slices(), dragged);
}

#[test]
fn nothing_changed_after_a_drag_is_no_step() {
    let mut w = drawn(demo_app(), [1440.0, 900.0]);
    drag_second_start(&mut w);
    w.state_mut().record("Nothing changed");
    w.run_steps(2);
    ctrl(&mut w, egui::Key::Z);
    assert_eq!(toast_text(w.state()), "Undone: Start flag of track 02 moved");
}

// ------------------------------------------------------------------ results under a drag

#[test]
fn skips_found_under_a_drag_wait_until_it_ends() {
    let spans = |w: &Side| w.state().faults.iter().map(|f| (f.start, f.end)).collect::<Vec<_>>();
    for cancel in [false, true] {
        let mut app = repair_app(&[(60.0, 62.0)]);
        app.selected_fault = Some(0);
        let slot = job(&mut app);
        let mut w = drawn(app, [1440.0, 900.0]);
        let [from, half, to] = [62.0, 64.0, 66.0].map(|t| at(&w, t, false));
        drag(&mut w, from, half);
        slot.lock().unwrap().1 = Some(vec![faults::Fault::manual(20.0, 21.8)]);
        w.run_steps(3);
        w.hover_at(to);
        w.run_steps(3);
        let held = spans(&w);
        assert!(held.len() == 1 && held[0].0 == 60.0 && held[0].1 > 65.0, "only the dragged end moves: {held:?}");
        if cancel {
            press(&mut w, egui::Key::Escape);
        }
        release(&mut w, to);
        w.run_steps(3);
        assert!(w.state().fault_job.is_none(), "taken after the drag");
        let end = if cancel { 62.0 } else { held[0].1 };
        assert_eq!(spans(&w), [(20.0, 21.8), (60.0, end)], "canceled: {cancel}");
        ctrl(&mut w, egui::Key::Z);
        assert_eq!(spans(&w), [(60.0, end)], "the search is a step of its own");
        if !cancel {
            ctrl(&mut w, egui::Key::Z);
            assert_eq!(spans(&w), [(60.0, 62.0)]);
        }
        assert!(!w.state().history.can_undo());
    }
}

#[test]
fn a_release_under_a_drag_waits_until_it_ends() {
    for cancel in [false, true] {
        let mut app = titles_app("");
        app.history.reset(app.doc());
        let slot = release_job(&mut app);
        let mut w = drawn(app, [1440.0, 900.0]);
        let before = w.state().slices();
        let start = before[1].0;
        let grab = egui::vec2(6.0, 0.0);
        let (from, to) = (at(&w, start, true) + grab, at(&w, start + 3.0, true) + grab);
        drag(&mut w, from, to);
        *slot.lock().unwrap() = Some(Ok(super::titles::demo_release(&[5])));
        w.run_steps(3);
        assert!(w.state().discogs.is_none() && !w.state().history.can_undo(), "nothing is recorded under the drag");
        if cancel {
            press(&mut w, egui::Key::Escape);
        }
        release(&mut w, to);
        w.run_steps(3);
        assert!(w.state().discogs.is_some(), "taken after the drag");
        ctrl(&mut w, egui::Key::Z);
        assert_eq!(toast_text(w.state()), "Undone: Titles from Discogs");
        if cancel {
            assert_eq!(w.state().slices(), before, "Esc puts the flag back");
        } else {
            assert!(w.state().slices()[1].0 > start + 2.0);
            ctrl(&mut w, egui::Key::Z);
            assert_eq!(toast_text(w.state()), "Undone: Start flag of track 02 moved");
        }
        assert!(!w.state().history.can_undo());
    }
}

#[test]
fn another_side_waits_for_the_end_of_a_drag() {
    let dir = settings_folder("side-under-drag");
    let b = dir.join("Side B.wav");
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    let start = w.state().slices()[1].0;
    let grab = egui::vec2(6.0, 0.0);
    let (from, to) = (at(&w, start, true) + grab, at(&w, start + 3.0, true) + grab);
    drag(&mut w, from, to);
    let slot = on_its_way(w.state_mut(), &b);
    arrive(&mut w, &slot, &b);
    assert_eq!(file_of(w.state()), "Side A.wav", "the button is still down");
    release(&mut w, to);
    w.run_steps(3);
    assert_eq!(file_of(w.state()), "Side B.wav");
    assert!(w.state().drag.is_none() && w.state().loading.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_drag_that_ends_unseen_holds_no_result_back() {
    // The waveform is not drawn while a side is loading: it does not see the button go up.
    let mut app = repair_app(&[(60.0, 62.0)]);
    app.selected_fault = Some(0);
    let mut w = drawn(app, [1440.0, 900.0]);
    let (from, to) = (at(&w, 62.0, false), at(&w, 66.0, false));
    drag(&mut w, from, to);
    let moved = w.state().faults[0].end;
    on_its_way(w.state_mut(), std::path::Path::new("Side B.wav"));
    w.run_steps(3);
    release(&mut w, to);
    w.run_steps(3);
    assert!(w.state().drag.is_none(), "the drag is over");
    w.state_mut().loading = None;
    let slot = job(w.state_mut());
    slot.lock().unwrap().1 = Some(vec![faults::Fault::manual(20.0, 21.8)]);
    w.run_steps(3);
    assert_eq!(w.state().faults.len(), 2);
    ctrl(&mut w, egui::Key::Z);
    assert_eq!(w.state().faults.iter().map(|f| f.end).collect::<Vec<_>>(), [moved], "the drag is a step");
    ctrl(&mut w, egui::Key::Z);
    assert_eq!(w.state().faults[0].end, 62.0);
}

#[test]
fn panning_holds_no_result_back() {
    let mut app = repair_app(&[]);
    app.show_range(10.0, 60.0);
    let slot = job(&mut app);
    let mut w = drawn(app, [1440.0, 900.0]);
    let (from, to) = (at(&w, 30.0, false), at(&w, 35.0, false));
    drag(&mut w, from, to);
    assert!(matches!(w.state().drag, Some(super::Drag::Pan { .. })));
    slot.lock().unwrap().1 = Some(vec![faults::Fault::manual(20.0, 21.8)]);
    w.run_steps(3);
    assert_eq!(w.state().faults.len(), 1);
}

#[test]
fn an_opening_that_comes_to_nothing_leaves_the_search_and_the_release() {
    for failed in [false, true] {
        let mut app = titles_app("");
        let (skips, release) = (job(&mut app), release_job(&mut app));
        app.start_loading(PathBuf::from("no such side.wav"));
        let slot = super::LoadSlot::default();
        app.loading.as_mut().unwrap().1 = slot.clone();
        skips.lock().unwrap().1 = Some(vec![faults::Fault::manual(20.0, 21.8)]);
        *release.lock().unwrap() = Some(Ok(super::titles::demo_release(&[5])));
        let mut w = drawn(app, [1440.0, 900.0]);
        w.run_steps(3);
        // They would change a side that may be gone in a moment.
        assert!(w.state().faults.is_empty() && w.state().discogs.is_none(), "nothing while it opens");
        if failed {
            *slot.lock().unwrap() = Some(Err("Can't read the file: gone".into()));
        } else {
            // The one over the waveform; the panel has its own for the release.
            let at = w.query_all_by_label("Cancel").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
            click(&mut w, at, egui::PointerButton::Primary);
        }
        w.run_steps(5);
        assert!(w.state().loading.is_none());
        assert_eq!(w.state().faults.len(), 1, "the search goes on, failed: {failed}");
        assert!(w.state().discogs.is_some(), "the release comes, failed: {failed}");
    }
}

// ------------------------------------------------------------------ fault times out of the way

/// A marker list with these regions (name, start, end).
fn marker_list(regions: &[(&str, f64, f64)]) -> String {
    let faults: Vec<faults::Fault> = regions.iter().map(|r| faults::Fault::manual(r.1, r.2)).collect();
    let text = faults::list_text(&faults);
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    for (line, r) in lines[2..].iter_mut().zip(regions) {
        *line = format!("{}{}", r.0, &line[line.find('\t').unwrap()..]);
    }
    lines.join("\r\n")
}

#[test]
fn a_fault_edge_moves_safely_whatever_lies_around_it() {
    let end = demo_app().duration();
    let around = [
        vec![(20.0, 30.0), (25.0, 26.0), (25.5, 40.0)],
        vec![(20.0, 20.001), (20.001, 20.002)],
        vec![(end + 5.0, end + 6.0)],
        vec![(end - 0.001, end)],
        vec![(0.0, 0.001)],
    ];
    for spans in around {
        for i in 0..spans.len() {
            for edge in [false, true] {
                for t in [-5.0, 0.0, 20.0, 25.7, 1e300, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                    let mut app = repair_app(&spans);
                    app.set_fault_edge(i, edge, t);
                    let f = &app.faults[i];
                    assert!(f.start.is_finite() && f.end > f.start, "{spans:?} {i} {edge} {t}: {} to {}", f.start, f.end);
                }
            }
        }
    }
}

#[test]
fn only_a_real_time_is_taken_as_one() {
    for text in ["nan", "NaN", "inf", "-inf", "infinity", "1e999", "-1", "1:-5", "1:nan", "1e308:0:0", ""] {
        assert_eq!(super::parse_time_input(text), None, "{text:?}");
    }
    for (text, t) in [("0", 0.0), ("1:05,5", 65.5), ("1:00:01", 3601.0), (" 20.25 ", 20.25)] {
        assert_eq!(super::parse_time_input(text), Some(t), "{text:?}");
    }
    let mut app = repair_app(&[(20.0, 21.0)]);
    app.selected_fault = Some(0);
    let mut w = drawn(app, [1440.0, 900.0]);
    field(&w, "End").click();
    w.run_steps(3);
    w.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    w.event(egui::Event::Text("nan".into()));
    w.run_steps(2);
    press(&mut w, egui::Key::Enter);
    assert_eq!(w.state().problem.as_ref().map(|p| p.what.as_str()), Some("\"nan\" is not a time"));
    assert_eq!(w.state().faults[0].end, 21.0);
}

#[test]
fn a_loaded_fault_list_fits_the_side() {
    let dir = settings_folder("fit-list");
    let end = demo_app().duration();
    let list = marker_list(&[
        ("Beyond", end + 1.0, end + 2.0),
        ("Over the end", end - 1.0, end + 2.0),
        ("Later", 60.0, 61.0),
        ("Around", 20.0, 30.0),
        ("Inside", 22.0, 23.0),
        ("Across", 28.0, 40.0),
        ("Note [keep]", 58.0, 60.5),
        ("Click", 50.0, 50.002),
    ]);
    let fitted = [(20.0, 30.0), (30.0, 40.0), (50.0, 50.002), (58.0, 60.0), (60.0, 61.0), (end - 1.0, end)];
    let check = |app: &SlicerApp| {
        assert_eq!(app.faults.len(), fitted.len(), "{:?}", app.faults);
        for (f, (a, b)) in app.faults.iter().zip(fitted) {
            assert!((f.start - a).abs() < 1e-6 && (f.end - b).abs() < 1e-6, "{f:?} is {a} to {b}");
        }
        assert_eq!(app.faults.iter().map(|f| f.remove).collect::<Vec<_>>(), [true, true, true, false, true, true]);
        let p = app.problem.as_ref().expect("says that some are missing");
        assert_eq!((p.what.as_str(), p.fix.as_str()), ("2 faults not loaded", "They are outside the recording or inside another fault."));
    };
    // By hand, and beside the side when it opens.
    let mut app = saving_app(&dir);
    std::fs::write(dir.join("other.txt"), &list).unwrap();
    app.load_faults_from(&dir.join("other.txt"));
    assert_eq!(toast_text(&app), "6 faults loaded");
    check(&app);
    std::fs::write(dir.join("Side A-faults.txt"), &list).unwrap();
    let app = saving_app(&dir);
    check(&app);
    assert!(app.unsaved().is_empty());
    let mut w = drawn(app, [1440.0, 900.0]);
    // Each edge can be dragged and typed.
    for i in 0..fitted.len() {
        for edge in [false, true] {
            w.state_mut().set_fault_edge(i, edge, 35.0);
        }
    }
    w.run_steps(3);
    // Nothing is said about a list that fits.
    std::fs::write(dir.join("good.txt"), marker_list(&[("One", 20.0, 21.0), ("Two", 21.0, 22.0)])).unwrap();
    w.state_mut().load_faults_from(&dir.join("good.txt"));
    assert_eq!(w.state().faults.len(), 2);
    assert!(w.state().problem.is_none());
    // The list beside the side is not replaced without a question: it holds more.
    let mut app = saving_app(&dir);
    app.add_fault(100.0, 101.0);
    app.save(&egui::Context::default(), None);
    assert!(matches!(app.dialog, Some(Dialog::Replace { .. })));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_fault_list_with_impossible_values_does_no_harm() {
    let dir = settings_folder("odd-list");
    for tags in ["[repeat 0 s]", "[repeat nan s]", "[repeat 1e-300 s]", "[repeat -1 s]", "[repeat inf s]", "[thump nan dB]", "[xfade nan ms]", "[xfade -5 ms]", "[xfade inf ms]", "[repeat 1.8 s] [score nan]"] {
        let list = marker_list(&[(&format!("Fault 01 [remove] {tags}"), 20.0, 21.0)]);
        std::fs::write(dir.join("Side A-faults.txt"), list).unwrap();
        let mut app = saving_app(&dir);
        app.select_fault(Some(0), true);
        app.close_up(0);
        let f = &app.faults[0];
        assert!(f.lag().is_none_or(|l| l > 0.1 && l.is_finite()), "{tags}: {f:?}");
        assert!(f.xfade_ms.is_finite() && f.xfade_ms >= 0.0 && f.score.is_finite(), "{tags}: {f:?}");
        assert!(!matches!(f.kind, faults::Kind::Thump { db } if !db.is_finite()), "{tags}");
        drawn(app, [1440.0, 900.0]);
    }
    for time in ["9223372036854775807:00:00,0", "00:00:01,5e999", "00:00:01,nan"] {
        let list = format!("Marker file version: 1\r\nTime format: Time\r\nOdd\t{time}\t00:00:30,0\t\r\n");
        std::fs::write(dir.join("Side A-faults.txt"), list).unwrap();
        let app = saving_app(&dir);
        assert!(app.faults.is_empty(), "{time}: {:?}", app.faults);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ the picture is kept

/// The spectrum picture that is painted, if any. Every new one has another number.
fn spectrum_picture(w: &Side) -> Option<egui::TextureId> {
    shapes(w).iter().map(egui::Shape::texture_id).find(|id| *id != egui::TextureId::default())
}

#[test]
fn the_spectrum_picture_is_made_again_only_when_it_changes() {
    let mut app = demo_app();
    app.spectro_mix = 0.5;
    let mut w = window(app, [1440.0, 900.0]);
    w.run_steps(4);
    let mut last = spectrum_picture(&w).expect("a picture");
    let mut frame = |what: &str, new: bool, change: fn(&mut SlicerApp)| {
        change(w.state_mut());
        w.step();
        let now = spectrum_picture(&w).expect(what);
        assert_eq!(now != last, new, "{what}");
        w.run_steps(3);
        assert_eq!(spectrum_picture(&w), Some(now), "{what}: once is enough");
        last = now;
    };
    frame("nothing changed", false, |_| ());
    frame("playing", false, |app| app.player.toggle());
    frame("the playhead", false, |app| app.player.seek(50.0));
    frame("the selection", false, |app| app.selected = Some(1));
    frame("the opacity", false, |app| app.spectro_mix = 0.3);
    frame("a fault", false, |app| app.add_fault(20.0, 21.0));
    frame("zoomed", true, |app| app.show_range(10.0, 60.0));
    frame("panned", true, |app| app.view_start += 1.0);
    frame("another end of the view", true, |app| app.view_len += 1.0);
    frame("another side", true, |app| {
        let (view_start, view_len) = (app.view_start, app.view_len);
        app.set_loaded(super::demo_side(true).0);
        (app.view_start, app.view_len) = (view_start, view_len);
    });
    // A panel takes from its width, a window of another height from its height.
    frame("no panel", true, |app| app.tool = None);
    w.set_size(egui::vec2(1440.0, 880.0));
    w.run_steps(2);
    let smaller = spectrum_picture(&w);
    assert_ne!(smaller, Some(last), "another height");
    w.run_steps(2);
    assert_eq!(spectrum_picture(&w), smaller);
    // Hidden for a while, it is still there.
    w.state_mut().spectro_mix = 0.0;
    w.run_steps(2);
    assert_eq!(spectrum_picture(&w), None);
    w.state_mut().spectro_mix = 1.0;
    w.run_steps(2);
    assert_eq!(spectrum_picture(&w), smaller);
}

#[test]
fn the_spectrum_picture_shows_the_loudest_of_every_pixel() {
    let sp = Spectro::build(&super::demo_side(false).0.audio);
    let end = demo_app().duration();
    let views = [(0.0, end), (40.0, 47.3), (100.0, 100.05), (end - 0.4, end), (end - 1.0, end + 5.0)];
    for (t0, t1) in views {
        for [cols, rows] in [[1101, 470], [640, 127], [333, 128], [97, 1], [1, 60]] {
            let picture = super::wave::spectro_image(&sp, (t0, t1), [cols, rows]);
            assert_eq!(picture.resolution(), [cols, rows]);
            for (i, pixel) in picture.pixels().iter().enumerate() {
                let (px, py) = (i % cols, i / cols);
                let slice = |px: usize| ((t0 + (t1 - t0) * px as f64 / cols as f64) / super::SPEC_HOP_S) as usize;
                let first = slice(px).min(sp.cols - 1);
                let last = slice(px + 1).clamp(first + 1, sp.cols);
                // The top row is the highest frequency.
                let band = ((rows - 1 - py) as f64 * (sp.rows - 1) as f64 / (rows - 1).max(1) as f64).round() as usize;
                let loudest = (first..last).map(|c| sp.db[c * sp.rows + band]).fold(f32::MIN, f32::max);
                let color = if loudest <= -90.0 { crate::ui::theme::color::CLEAR } else { Spectro::color(loudest) };
                assert_eq!(*pixel, color, "{t0} to {t1}, {cols} x {rows}: {px}, {py}");
            }
        }
    }
}

// ------------------------------------------------------------------ what another side keeps

#[test]
fn the_track_count_belongs_to_one_side() {
    let dir = settings_folder("count-next-side");
    let mut app = demo_app();
    app.tool = Some(Tool::Titles);
    open_side(&mut app, &dir.join("Album Side A.wav"));
    app.set_release(super::titles::demo_release(&[3, 4]));
    app.settings.min_gap += 0.1;
    let shortest = app.settings.min_gap;
    app.split_into(3);
    assert_eq!(app.slices().len(), 3);
    open_side(&mut app, &dir.join("Album Side B.wav"));
    assert_eq!((app.settings.track_count, app.applied.track_count), (0, 0), "Auto again");
    assert_eq!(app.settings.min_gap, shortest, "the other settings stay");
    assert_eq!(app.slices().len(), 5, "as many as are found");
    assert_eq!(app.tool_dot(Tool::Split), None, "nothing is changed yet");
    assert_eq!(chosen(&app).as_deref(), Some("B"), "the release follows");
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(!disabled(&w, "Split into 4"));
    button(&w, "Split into 4").click();
    w.run_steps(3);
    assert_eq!(w.state().slices().len(), 4);
    assert!(w.state().tool_dot(Tool::Split).is_some());
    // Undo brings back the state this side was opened in.
    while w.state().history.can_undo() {
        ctrl(&mut w, egui::Key::Z);
    }
    assert_eq!((w.state().settings.track_count, w.state().slices().len()), (0, 5));
    assert_eq!(w.state().tool_dot(Tool::Split), None);
    // Reset goes back to Auto, too.
    w.state_mut().split_into(4);
    w.state_mut().tool = Some(Tool::Split);
    w.run_steps(3);
    button(&w, "Reset").click();
    w.run_steps(3);
    assert_eq!((w.state().settings.track_count, w.state().slices().len()), (0, 5));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_licenses_open_from_settings_scroll_by_key_and_lead_back() {
    let dir = settings_folder("licenses");
    let lines = |w: &Side| -> Vec<String> {
        shapes(w).into_iter().filter_map(|s| if let egui::Shape::Text(t) = s { Some(t.galley.text().to_owned()) } else { None }).collect()
    };
    for size in [[960.0, 600.0], [1440.0, 900.0]] {
        let mut w = drawn(settings_app(&dir), size);
        type_fake_token(&mut w);
        focus(&mut w, "Show");
        press(&mut w, egui::Key::Enter);
        assert_eq!(w.state().dialog, Some(Dialog::Licenses));
        w.run_steps(3);
        assert!(lines(&w).iter().any(|t| t == "Vinyl Slicer"), "the start: {:?}", lines(&w));
        press(&mut w, egui::Key::PageDown);
        w.run_steps(3);
        assert!(!lines(&w).iter().any(|t| t == "Vinyl Slicer"), "a page further");
        press(&mut w, egui::Key::End);
        w.run_steps(3);
        let end = crate::licenses::text().trim_end().lines().last().unwrap();
        assert!(lines(&w).iter().any(|t| t == end), "the end: {:?}", lines(&w));
        assert!(lines(&w).len() < 400, "only the lines in view are painted");
        press(&mut w, egui::Key::Home);
        w.run_steps(3);
        assert!(lines(&w).iter().any(|t| t == "Vinyl Slicer"), "the start again");
        press(&mut w, egui::Key::Tab);
        assert!(has_focus(&w, "Close"), "{:?}", focused(&w));
        press(&mut w, egui::Key::Escape);
        assert_eq!(w.state().dialog, Some(Dialog::Settings), "Esc closes only the licenses");
        answer(&mut w, "Save settings");
        assert_eq!(stored::tokens(), [Some(FAKE_TOKEN.to_owned())], "the draft is still there");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn another_side_leaves_settings_open_with_what_was_typed() {
    let dir = settings_folder("settings-next-side");
    let b = dir.join("Side B.wav");
    // A side that was on its way, and a file dropped on the open dialog.
    for dropped in [false, true] {
        let mut app = settings_app(&dir);
        app.dialog = Some(Dialog::Settings);
        let mut w = drawn(app, [1440.0, 900.0]);
        type_fake_token(&mut w);
        if dropped {
            drop_files(&mut w, std::slice::from_ref(&b));
            // There is no such file, and its thread may already have said so.
            assert!(w.state().loading.is_some() || w.state().problem.is_some(), "it is being opened");
        }
        let slot = on_its_way(w.state_mut(), &b);
        w.run_steps(3);
        assert_eq!(w.state().dialog, Some(Dialog::Settings), "while it loads, dropped: {dropped}");
        arrive(&mut w, &slot, &b);
        assert_eq!(file_of(w.state()), "Side B.wav");
        assert_eq!(w.state().dialog, Some(Dialog::Settings), "dropped: {dropped}");
        answer(&mut w, "Save settings");
        assert_eq!(stored::tokens(), [Some(FAKE_TOKEN.to_owned())]);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn original_chosen_for_a_lossy_side_does_not_stay_for_the_next() {
    let dir = settings_folder("format-next-side");
    let (lossy, lossless) = (dir.join("Side A.mp3"), dir.join("Side B.wav"));
    let fresh = |format: Format| {
        let mut app = demo_app();
        app.ffmpeg = Some("stand-in-ffmpeg".into());
        app.format = format;
        app
    };
    for own in [Format::Flac, Format::Wav] {
        let mut app = fresh(own);
        open_side(&mut app, &lossy);
        assert!(app.format == Format::Copy, "chosen for a lossy side");
        open_side(&mut app, &lossy);
        assert!(app.format == Format::Copy, "and for the next one");
        open_side(&mut app, &lossless);
        assert!(app.format == own, "the person's own choice is back");
    }
    // What the person chose stays.
    let mut app = fresh(Format::Copy);
    open_side(&mut app, &lossy);
    open_side(&mut app, &lossless);
    assert!(app.format == Format::Copy, "Original was chosen before");
    for (clicks, format) in [(&["WAV", "Original"][..], Format::Copy), (&["WAV"], Format::Wav)] {
        let mut app = fresh(Format::Flac);
        open_side(&mut app, &lossy);
        app.dialog = Some(Dialog::Export);
        let mut w = drawn(app, [1440.0, 900.0]);
        for name in clicks {
            button(&w, name).click();
            w.run_steps(3);
        }
        open_side(w.state_mut(), &lossless);
        assert!(w.state().format == format, "{clicks:?}");
    }
    // Without ffmpeg there is no Original for a lossy side.
    let mut app = fresh(Format::Flac);
    app.ffmpeg = None;
    open_side(&mut app, &lossy);
    assert!(app.format == Format::Flac);
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ time per frame

/// 25 minutes of noise in five tracks with a pause of 3 s after each.
fn long_side() -> Loaded {
    const RATE: u32 = 44_100;
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let samples: Vec<f32> = (0..25 * 60 * RATE)
        .flat_map(|i| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let noise = (seed >> 40) as f32 / 8_388_608.0 - 1.0;
            let v = noise * if (i / RATE) % 300 < 297 { 0.4 } else { 0.001 };
            [v, v * 0.9]
        })
        .collect();
    let a = audio::AudioData { rate: RATE, channels: 2, bits: 16, samples: Arc::new(samples), name: "Long side".into(), path: None };
    Loaded { peaks: Peaks::build(&a), analysis: detect::analyse(&a), spectro: Spectro::build(&a), audio: a }
}

/// Measures how long a frame of the playing window takes up to the triangles for the
/// graphics card, which gets the picture after that:
/// `cargo test --release time_per_frame -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, only meaningful in a release build"]
fn time_per_frame() {
    type Move = fn(&mut SlicerApp, usize);
    let views: [(&str, Move); 4] = [
        ("whole side", |app, _| app.show_range(0.0, 1500.0)),
        ("zoomed in", |app, _| app.show_range(290.0, 310.0)),
        ("panning", |app, i| app.show_range(100.0 + i as f64, 1300.0 + i as f64)),
        ("zooming", |app, i| app.show_range(i as f64, 1500.0 - i as f64)),
    ];
    let mut app = SlicerApp::fresh(None);
    app.set_loaded(long_side());
    app.toast = None;
    app.player.toggle();
    for size in [[1440.0, 900.0], [2560.0, 1400.0]] {
        for mix in [0.5, 0.0] {
            app.spectro_mix = mix;
            for (name, change) in views {
                let ctx = egui::Context::default();
                crate::ui::theme::apply(&ctx);
                let mut times: Vec<f64> = (0..40)
                    .map(|i| {
                        change(&mut app, i);
                        let input = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
                            time: Some(i as f64 / 60.0),
                            ..Default::default()
                        };
                        let start = std::time::Instant::now();
                        let mut out = ctx.run_ui(input, |ui| app.draw(ui));
                        let triangles = ctx.tessellate(out.shapes, out.pixels_per_point);
                        let time = start.elapsed().as_secs_f64() * 1000.0;
                        out.textures_delta.clear();
                        assert!(!triangles.is_empty());
                        time
                    })
                    .skip(5)
                    .collect();
                times.sort_by(f64::total_cmp);
                let (median, worst) = (times[times.len() / 2], times[times.len() - 1]);
                println!("{:>4} x {:<4} mix {mix} {name:<10} median {median:6.1} ms, worst {worst:6.1} ms", size[0], size[1]);
            }
        }
    }
}

// ------------------------------------------------------------------ clear words

/// Whether the Save button is drawn in the primary color.
fn save_is_blue(w: &Side) -> bool {
    let at = button(w, "Save cut list").rect();
    w.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.rect == at && r.fill == crate::ui::theme::color::PRIMARY))
}

#[test]
fn save_is_blue_exactly_while_something_is_not_saved() {
    let dir = settings_folder("due");
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    assert!(save_is_blue(&w) && w.query_by_label("Not saved yet").is_some());
    button(&w, "Save cut list").click();
    w.run_steps(3);
    w.hover_at(egui::pos2(500.0, 300.0));
    w.run_steps(3);
    assert!(!save_is_blue(&w) && w.query_by_label("Saved").is_some());
    assert!(!disabled(&w, "Save cut list"));

    // Another file type is not written yet; without it all is as before.
    button(&w, "Save options").click();
    w.run_steps(3);
    assert!(w.query_by_label("Text files next to the audio").is_some());
    w.get_by_label("LosslessCut project").click();
    w.run_steps(3);
    assert!(save_is_blue(&w) && w.query_by_label("Not saved yet").is_some());
    w.get_by_label("LosslessCut project").click();
    w.run_steps(3);
    assert!(!save_is_blue(&w) && w.query_by_label("Saved").is_some());

    // The same side, opened again: its files hold it.
    let w = drawn(saving_app(&dir), [1440.0, 900.0]);
    assert!(!save_is_blue(&w) && w.query_by_label("Saved").is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_save_that_failed_is_not_called_saved() {
    let dir = settings_folder("half");
    std::fs::create_dir(dir.join("Side A.cue")).unwrap();
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    button(&w, "Save cut list").click();
    w.run_steps(3);
    assert!(w.state().problem.is_some());
    assert!(w.query_by_label("Saved").is_none() && w.query_by_label("Not saved yet").is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_side_that_needs_ffmpeg_offers_to_get_and_to_choose_it() {
    let dir = settings_folder("needs");
    let mut app = SlicerApp::fresh(None);
    app.opening = Some(dir.join("Side B.opus"));
    app.ffmpeg = None;
    fail_to_open(&mut app, load_error(&dir, "ffmpeg not found"));
    app.system.pick_ffmpeg = || Some("tools/ffmpeg.exe".into());
    app.system.is_ffmpeg = |_| false;
    let mut w = drawn(app, [640.0, 400.0]);
    texts_are_whole(&w, "needs ffmpeg");
    in_order(&tab_order(&mut w), &["Get ffmpeg", "Choose ffmpeg…", "Dismiss"]);
    // Another side that was opened and canceled since does not take its place.
    w.state_mut().opening = Some(dir.join("Other.flac"));
    button(&w, "Get ffmpeg").click();
    w.run_steps(3);
    assert_eq!(w.state().opened, [crate::update::FFMPEG_GUIDE]);

    button(&w, "Choose ffmpeg…").click();
    w.run_steps(3);
    let p = w.state().problem.as_ref().unwrap();
    assert_eq!((p.what.as_str(), p.needs_ffmpeg.is_some()), ("This is not ffmpeg", true));
    assert!(w.state().ffmpeg.is_none() && w.state().loading.is_none());

    w.state_mut().system.is_ffmpeg = |_| true;
    button(&w, "Choose ffmpeg…").click();
    w.step();
    assert_eq!(w.state().ffmpeg.as_deref(), Some(std::path::Path::new("tools/ffmpeg.exe")));
    assert_eq!(loading(w.state()), Some("Side B.opus"), "the side is opened again");
    assert!(w.state().problem.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_a_missing_ffmpeg_offers_ffmpeg() {
    let dir = settings_folder("other");
    let mut app = demo_app();
    app.opening = Some(dir.join("Side B.opus"));
    fail_to_open(&mut app, load_error(&dir, "ffmpeg cannot read the file: Invalid data"));
    assert!(app.problem.as_ref().unwrap().needs_ffmpeg.is_none());
    fail_to_open(&mut app, "Can't read the file: gone".into());
    assert!(app.problem.as_ref().unwrap().needs_ffmpeg.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn titles_say_where_the_release_link_comes_from() {
    let note = "Copy the link of your record's page on Discogs.";
    let mut w = drawn(titles_app(""), [1440.0, 900.0]);
    assert!(w.query_by_label(note).is_some());
    w.state_mut().discogs_ref = "https://www.discogs.com/master/123-Some-Record".into();
    w.run_steps(3);
    assert!(w.query_by_label(note).is_none());
    button(&w, "Load release").click();
    w.run_steps(3);
    assert!(w.state().release_jobs.is_empty());
    assert_eq!(w.state().problem.as_ref().unwrap().what, "That link covers several versions");
}

#[test]
fn split_and_join_are_words_where_there_is_room() {
    for (size, words) in [([1440.0, 900.0], true), ([960.0, 600.0], true), ([640.0, 400.0], false)] {
        let w = table_with(Some(2), size);
        for name in ["Split at playhead", "Join with previous"] {
            let r = button(&w, name).rect();
            assert_eq!(r.width() > 60.0, words, "{name} at {size:?}: {r:?}");
        }
        controls_are_inside(&w, size, "track actions");
    }
}

/// The bottom line about saving, and whether Save is blue.
fn save_look(w: &mut Side) -> (String, bool) {
    w.hover_at(egui::pos2(500.0, 300.0));
    w.run_steps(3);
    let texts = ["Saved", "Not saved yet", "Saved files differ", "No cut list chosen", "Unsaved: tracks"];
    let shown: Vec<&str> = texts.into_iter().filter(|t| w.query_by_label(t).is_some()).collect();
    assert_eq!(shown.len(), 1, "{shown:?}");
    (shown[0].into(), save_is_blue(w))
}

#[test]
fn a_side_with_corrected_cuts_on_disk_does_not_ask_to_be_saved_again() {
    let dir = settings_folder("reopened");
    let ctx = egui::Context::default();
    let mut app = saving_app(&dir);
    app.add_cut(second_track_middle(&app));
    app.save(&ctx, None);
    let mut w = drawn(app, [1440.0, 900.0]);
    assert_eq!(save_look(&mut w), ("Saved".into(), false));
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    assert_eq!(save_look(&mut w), ("Saved".into(), false), "the saved cuts load");

    // Lists that cannot be loaded leave the detected cuts, so the files differ.
    std::fs::write(dir.join("Side A.txt"), crate::export::rx_marker_text(&[(0.0, 9000.0)])).unwrap();
    std::fs::write(dir.join("Side A.cue"), "not a CUE sheet").unwrap();
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    assert_eq!(save_look(&mut w), ("Saved files differ".into(), false));

    // The same cut again, another file type and back, then Undo: the files still differ.
    let at = second_track_middle(w.state());
    w.state_mut().add_cut(at);
    w.state_mut().sidecar.llc = true;
    w.state_mut().on_disk = w.state().compare_files();
    w.state_mut().sidecar.llc = false;
    w.state_mut().on_disk = w.state().compare_files();
    w.state_mut().undo();
    assert_eq!(save_look(&mut w), ("Saved files differ".into(), false));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn another_file_type_during_an_edit_does_not_change_what_was_saved() {
    let dir = settings_folder("types");
    let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
    button(&w, "Save cut list").click();
    w.run_steps(3);
    let at = second_track_middle(w.state());
    w.state_mut().add_cut(at);
    assert_eq!(save_look(&mut w), ("Unsaved: tracks".into(), true));
    button(&w, "Save options").click();
    w.run_steps(3);
    for _ in 0..2 {
        w.get_by_label("LosslessCut project").click();
        w.run_steps(3);
    }
    w.state_mut().undo();
    assert_eq!(save_look(&mut w), ("Saved".into(), false));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn without_a_cut_list_chosen_nothing_is_called_saved() {
    let dir = settings_folder("no-list");
    let mut app = saving_app(&dir);
    app.sidecar = crate::export::SidecarChoice { cue: false, llc: false, markers: false };
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Save cut list").click();
    w.run_steps(3);
    assert_eq!(files_in(&dir), ["Side A-tracks.txt"]);
    assert_eq!(save_look(&mut w), ("No cut list chosen".into(), false));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn titles_written_by_hand_are_no_saved_cuts() {
    for names in ["01. One\n02. Two\n03. Three\n04. Four\n05. Five\n", "One\nTwo\n", "One\nTwo\nThree\nFour\nFive\n"] {
        let dir = settings_folder("by-hand");
        std::fs::write(dir.join("Side A-tracks.txt"), names).unwrap();
        let mut w = drawn(saving_app(&dir), [1440.0, 900.0]);
        assert_eq!(save_look(&mut w), ("Not saved yet".into(), true), "{names:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn the_save_state_stays_off_the_view_controls_in_the_smallest_window() {
    use super::save::OnDisk;
    let dir = settings_folder("narrow-state");
    for (on_disk, cue, text) in [(OnDisk::Differs, true, "Files differ"), (OnDisk::Missing, false, "No cut list"), (OnDisk::Missing, true, "Not saved yet")] {
        let mut app = saving_app(&dir);
        app.on_disk = on_disk;
        app.sidecar = crate::export::SidecarChoice { cue, llc: false, markers: false };
        let w = drawn(app, [640.0, 400.0]);
        let (state, wave) = (w.get_by_label(text).rect(), button(&w, "Wave").rect());
        assert!(state.right() <= wave.left() + 12.0, "{text}: {state:?} {wave:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ saved cuts

use super::cutbar::CutBar;
use crate::export::{SidecarChoice, Slice};

const ALBUM: &str = "The Testers - Saved";

/// Cuts that differ from the detected ones by about 2 s. Tracks 01 and 02 have a pause
/// between them, 02 and 03 touch, and the last end is moved.
fn saved_regions() -> Vec<(f64, f64)> {
    let d = demo_app().slices();
    assert!(d.len() >= 4, "{d:?}");
    let last = d[d.len() - 1];
    let touch = d[2].0 + 2.0123456789;
    vec![(d[0].0 + 2.0, d[0].1 - 2.0), (d[1].0 + 2.0, touch), (touch, d[2].1 - 2.0), (d[3].0 + 2.0, last.1 - 2.0123456789)]
}

fn slices_of(regions: &[(f64, f64)], titles: &[&str]) -> Vec<Slice> {
    let title = |i: usize| titles.get(i).map_or_else(|| super::save::placeholder(i), |t| t.to_string());
    regions.iter().enumerate().map(|(i, &(start, end))| Slice { start, end, title: title(i) }).collect()
}

/// A list file: its name in the folder of the side, and its text.
fn lists(regions: &[(f64, f64)], titles: &[&str], choice: SidecarChoice) -> Vec<(String, String)> {
    crate::export::sidecar_texts(std::path::Path::new("Side.wav"), ALBUM, &slices_of(regions, titles), choice)
        .into_iter()
        .map(|(path, text)| (path.file_name().unwrap().to_string_lossy().into_owned(), text))
        .collect()
}

const CUE_AND_MARKERS: SidecarChoice = SidecarChoice { cue: true, llc: false, markers: true };

/// What Save writes for these tracks.
fn all_lists(regions: &[(f64, f64)], titles: &[&str]) -> Vec<(String, String)> {
    let mut files = lists(regions, titles, CUE_AND_MARKERS);
    let names: Vec<String> = slices_of(regions, titles).into_iter().map(|s| s.title).collect();
    files.push(("Side-tracks.txt".into(), crate::export::names_text(&names)));
    files
}

/// The demo side opened as `Side.wav` in a folder of its own that holds `files`.
fn opened_with(name: &str, files: &[(String, String)]) -> (SlicerApp, PathBuf) {
    let dir = settings_folder(&format!("saved-cuts-{name}"));
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    let mut app = demo_app();
    open_side(&mut app, &dir.join("Side.wav"));
    app.tool = Some(Tool::Split);
    (app, dir)
}

#[track_caller]
fn assert_times(got: &[(f64, f64)], want: &[(f64, f64)]) {
    assert_eq!(got.len(), want.len(), "{got:?} / {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g.0 - w.0).abs() < 1e-6 && (g.1 - w.1).abs() < 1e-6, "{got:?} / {want:?}");
    }
}

#[test]
fn saved_cuts_load_exactly_as_saved() {
    let want = saved_regions();
    let files = all_lists(&want, &[]);
    let (mut app, dir) = opened_with("exact", &files);
    assert_times(&app.slices(), &want);
    assert!(app.from_saved && app.edited);
    assert!(matches!(app.cut_bar, Some(CutBar::Swap(_))));
    assert!(app.unsaved().is_empty(), "{:?}", app.unsaved());
    assert_eq!(app.on_disk, super::save::OnDisk::Same);
    assert!(app.history.undo().is_none(), "loading is no step");
    // Saving at once changes no file and asks nothing.
    app.save(&egui::Context::default(), None);
    assert!(app.dialog.is_none());
    for (file, text) in &files {
        assert_eq!(&read(&dir, file), text, "{file}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn opening_saved_cuts_changes_no_file() {
    let files = lists(&saved_regions(), &[], SidecarChoice { cue: false, llc: false, markers: true });
    let (_, dir) = opened_with("untouched", &files);
    assert_eq!(files_in(&dir), ["Side.txt"]);
    assert_eq!(read(&dir, "Side.txt"), files[0].1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_typed_album_comes_back() {
    let (app, dir) = opened_with("album", &all_lists(&saved_regions(), &[]));
    assert_eq!(app.album, ALBUM);
    assert_eq!(app.on_disk, super::save::OnDisk::Same);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn titles_beside_the_side_go_to_the_saved_tracks() {
    let regions = &saved_regions()[..3];
    let mut files = lists(regions, &["Cue 1", "Cue 2", "Cue 3"], CUE_AND_MARKERS);
    files.push(("Side-tracks.txt".into(), "One\r\nTwo\r\nThree\r\n".into()));
    let (app, dir) = opened_with("names", &files);
    assert_eq!(app.titles, ["One", "Two", "Three"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn without_a_titles_file_the_cue_sheet_names_the_tracks() {
    let regions = saved_regions();
    let (app, dir) = opened_with("cue-titles", &lists(&regions, &["A", "", "C"], CUE_AND_MARKERS));
    // An empty title does not replace a placeholder.
    assert_eq!(app.titles, ["A", "Track 02", "C", "Track 04"]);
    assert!(app.unsaved().is_empty(), "{:?}", app.unsaved());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The lists of the saved cuts with the titles A to D, and a titles file with `names`.
fn lists_and_names(names: &[&str]) -> Vec<(String, String)> {
    let mut files = lists(&saved_regions(), &["A", "B", "C", "D"], CUE_AND_MARKERS);
    files.push(("Side-tracks.txt".into(), names.iter().map(|n| format!("{n}\r\n")).collect()));
    files
}

/// What a command line run writes for five detected tracks.
const PLACEHOLDERS: [&str; 5] = ["Track 01", "Track 02", "Track 03", "Track 04", "Track 05"];

#[test]
fn a_placeholder_line_does_not_hide_a_title_of_the_cue_sheet() {
    let files = lists_and_names(&PLACEHOLDERS);
    let (app, dir) = opened_with("placeholders", &files);
    assert_eq!(app.titles, ["A", "B", "C", "D"]);
    assert!(app.unsaved().is_empty(), "{:?}", app.unsaved());
    // Save would replace the titles file, so the files differ.
    assert_eq!(app.on_disk, super::save::OnDisk::Differs);
    for (file, text) in &files {
        assert_eq!(&read(&dir, file), text, "{file}");
    }
    let mut w = drawn(app, [1440.0, 900.0]);
    assert_eq!(save_look(&mut w).0, "Saved files differ");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_real_name_still_wins_over_the_cue_sheet() {
    let (app, dir) = opened_with("real-name", &lists_and_names(&["Real", "Track 02", "Track 01"]));
    // The placeholder of another place is a name.
    assert_eq!(app.titles, ["Real", "B", "Track 01", "D"]);
    assert!(app.unsaved().is_empty(), "{:?}", app.unsaved());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn placeholders_do_not_come_back_over_the_cue_titles() {
    for (name, file, want) in [("again-all", &PLACEHOLDERS[..], "A"), ("again-mixed", &["Real", "Track 02", "Track 03"], "Real")] {
        let titles = [want, "B", "C", "D"];
        let (mut app, dir) = opened_with(name, &lists_and_names(file));
        assert_eq!(app.titles, titles);
        app.find_cuts_again();
        for title in titles {
            assert!(app.titles.iter().any(|t| t == title), "{title}: {:?}", app.titles);
        }
        app.undo();
        assert_eq!(app.titles, titles);
        app.redo();
        let Some(CutBar::Swap(c)) = &app.cut_bar else { panic!("no swap bar") };
        app.use_saved_cuts(c.clone());
        assert_eq!(app.titles, titles);
        app.undo();
        app.undo();
        assert_eq!(app.titles, titles);
        app.load_names_from_side();
        assert_eq!(app.titles, titles);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn beside_a_titles_file_the_cue_titles_outrank_a_carried_release() {
    let dir = settings_folder("saved-cuts-release-placeholders");
    for (file, text) in lists_and_names(&PLACEHOLDERS) {
        std::fs::write(dir.join(file.replace("Side", "Album Side B")), text).unwrap();
    }
    let mut app = side_a_of_a_release(&dir);
    open_side(&mut app, &dir.join("Album Side B.wav"));
    assert_eq!(chosen(&app).as_deref(), Some("B"));
    assert_eq!(app.titles, ["A", "B", "C", "D"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Titles files for four saved tracks: a real name on the first, a middle and the last
/// track, and a short file.
const REAL_NAMES: [&[&str]; 4] = [
    &["Real", "Track 02", "Track 03", "Track 04"],
    &["Track 01", "Track 02", "Real", "Track 04"],
    &["Track 01", "Track 02", "Track 03", "Real"],
    &["Real"],
];

/// The side "Album Side B" with saved cuts and a titles file with `lines`. With `sheet`,
/// the CUE sheet has the titles A to D, else only the marker list is there. With
/// `release`, it opens after side A of the same release.
fn side_b(name: &str, lines: &[&str], sheet: bool, release: bool) -> (SlicerApp, PathBuf) {
    let dir = settings_folder(&format!("saved-cuts-b-{name}"));
    let choice = SidecarChoice { cue: sheet, llc: false, markers: true };
    let mut files = lists(&saved_regions(), &["A", "B", "C", "D"], choice);
    files.push(("Side-tracks.txt".into(), lines.iter().map(|n| format!("{n}\r\n")).collect()));
    for (file, text) in files {
        std::fs::write(dir.join(file.replace("Side", "Album Side B")), text).unwrap();
    }
    let mut app = if release { side_a_of_a_release(&dir) } else { demo_app() };
    open_side(&mut app, &dir.join("Album Side B.wav"));
    (app, dir)
}

/// Each track has its title of `list`. Below the list, the release names the tracks,
/// else they have placeholders.
#[track_caller]
fn assert_titles_of(app: &SlicerApp, list: &[&str], count: usize) {
    let release = app.release_titles();
    let want: Vec<String> = (0..count)
        .map(|i| list.get(i).map(|t| t.to_string()).or_else(|| release.get(i).cloned()).unwrap_or_else(|| super::save::placeholder(i)))
        .collect();
    assert_eq!(app.titles, want);
}

/// To other counts of tracks and back, from the side as opened with the titles `list`.
#[track_caller]
fn swap_and_split(mut app: SlicerApp, list: &[&str]) {
    let file = app.side_path().map(|p| crate::export::sidecars(&p).names).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(app.unsaved().is_empty(), "{:?}", app.unsaved());
    assert_titles_of(&app, list, 4);
    let Some(CutBar::Swap(c)) = &app.cut_bar else { panic!("no swap bar") };
    let c = c.clone();
    let read = |app: &mut SlicerApp, count| {
        app.load_names_from_side();
        assert_titles_of(app, list, count);
    };
    read(&mut app, 4);
    // Three tracks from the start.
    app.settings.track_count = 3;
    app.find_cuts_again();
    assert_titles_of(&app, list, 3);
    read(&mut app, 3);
    app.use_saved_cuts(c.clone());
    assert_titles_of(&app, list, 4);
    read(&mut app, 4);
    // All pauses, then "Split into 3", as the slider does it.
    app.find_cuts_again();
    let all = app.titles.len();
    assert!(all > 4);
    assert_titles_of(&app, list, all);
    read(&mut app, all);
    app.settings.track_count = 3;
    app.sync_detection();
    assert_titles_of(&app, list, 3);
    read(&mut app, 3);
    app.undo();
    assert_titles_of(&app, list, app.titles.len());
    app.redo();
    assert_titles_of(&app, list, app.titles.len());
    app.use_saved_cuts(c);
    assert_titles_of(&app, list, 4);
    app.undo();
    assert_titles_of(&app, list, app.titles.len());
    app.redo();
    assert_titles_of(&app, list, 4);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
}

#[test]
fn a_real_name_beside_a_cue_sheet_survives_every_count_of_tracks() {
    let merged: [[&str; 4]; 4] = [["Real", "B", "C", "D"], ["A", "B", "Real", "D"], ["A", "B", "C", "Real"], ["Real", "B", "C", "D"]];
    for (i, (lines, want)) in REAL_NAMES.iter().zip(&merged).enumerate() {
        for release in [false, true] {
            let (app, dir) = side_b(&format!("sheet-{i}-{release}"), lines, true, release);
            swap_and_split(app, want);
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}

#[test]
fn without_a_cue_sheet_the_titles_file_counts_as_it_is() {
    for (i, lines) in REAL_NAMES.iter().enumerate() {
        for release in [false, true] {
            let (app, dir) = side_b(&format!("no-sheet-{i}-{release}"), lines, false, release);
            swap_and_split(app, lines);
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}

#[test]
fn titles_from_names_the_file_only_when_it_gave_a_name() {
    let file = ("Names file", "Album Side B-tracks.txt".to_string());
    for release in [false, true] {
        let (app, dir) = side_b(&format!("from-real-{release}"), REAL_NAMES[2], true, release);
        assert_eq!(app.titles_from(), file);
        std::fs::remove_dir_all(&dir).unwrap();
        // All titles are those of the CUE sheet.
        let (mut app, dir) = side_b(&format!("from-sheet-{release}"), &PLACEHOLDERS[..4], true, release);
        assert_eq!(app.titles_from(), ("Typed by hand", String::new()));
        app.load_names_from_side();
        assert_eq!(app.titles_from(), ("Typed by hand", String::new()));
        std::fs::remove_dir_all(&dir).unwrap();
    }
    let (app, dir) = side_b("from-no-sheet", &PLACEHOLDERS[..4], false, false);
    assert_eq!(app.titles_from(), file);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn save_asks_before_it_drops_a_line_of_the_titles_file() {
    let (mut app, dir) = opened_with("long-file", &lists_and_names(&["Track 01", "Track 02", "Track 03", "Track 04", "Bonus"]));
    assert!(app.unsaved().is_empty(), "{:?}", app.unsaved());
    app.save(&egui::Context::default(), None);
    assert!(app.dialog.is_some());
    assert!(read(&dir, "Side-tracks.txt").contains("Bonus"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn finding_again_and_undo_swap_the_cuts() {
    let want = saved_regions();
    let detected = demo_app().slices();
    let (mut app, dir) = opened_with("swap", &all_lists(&want, &["A", "B", "C", "D"]));
    app.find_cuts_again();
    assert_times(&app.slices(), &detected);
    assert!(!app.from_saved && !app.edited);
    app.undo();
    assert_times(&app.slices(), &want);
    assert!(app.from_saved && app.edited);
    assert_eq!(app.titles, ["A", "B", "C", "D"]);
    app.redo();
    assert_times(&app.slices(), &detected);
    assert!(!app.from_saved);
    let Some(CutBar::Swap(c)) = &app.cut_bar else { panic!("no swap bar") };
    app.use_saved_cuts(c.clone());
    assert_times(&app.slices(), &want);
    assert!(app.from_saved && app.edited && app.selected.is_none());
    assert_eq!(app.titles, ["A", "B", "C", "D"]);
    assert!(matches!(app.cut_bar, Some(CutBar::Swap(_))));
    app.undo();
    assert_times(&app.slices(), &detected);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_slider_leaves_saved_cuts_alone() {
    let want = saved_regions();
    let (mut app, dir) = opened_with("slider", &all_lists(&want, &[]));
    app.settings.sensitivity = 0.6;
    app.settings.post_roll = 2.0;
    app.sync_detection();
    assert_times(&app.slices(), &want);
    assert!(app.from_saved);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn keeping_pauses_and_back_returns_the_saved_ends() {
    let want = saved_regions();
    let (app, dir) = opened_with("pauses", &all_lists(&want, &[]));
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(!w.state().settings.gapless);
    button(&w, "Keep").click();
    w.run_steps(3);
    let kept = w.state().slices();
    for pair in kept.windows(2) {
        assert!((pair[0].1 - pair[1].0).abs() < 1e-6, "{kept:?}");
    }
    assert_times(&kept[3..], &want[3..]);
    button(&w, "Leave out").click();
    w.run_steps(3);
    assert_times(&w.state().slices(), &want);
    // Reset puts Pauses back to "Leave out". The saved ends stay then, too.
    button(&w, "Keep").click();
    w.run_steps(3);
    button(&w, "Reset").click();
    w.run_steps(3);
    assert!(!w.state().settings.gapless);
    assert_times(&w.state().slices(), &want);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_end_moved_by_hand_stays_when_pauses_are_kept() {
    let want = saved_regions();
    let (mut app, dir) = opened_with("hand-end", &all_lists(&want, &[]));
    app.type_end(0, &super::fmt_time(want[0].1 - 3.0));
    let moved = app.slices()[0];
    assert!(app.from_saved);
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Keep").click();
    w.run_steps(3);
    assert_eq!(w.state().slices()[0], moved);
    button(&w, "Leave out").click();
    w.run_steps(3);
    assert_eq!(w.state().slices()[0], moved);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn saved_tracks_that_touch_move_together() {
    let d = demo_app().slices();
    let (a, b) = (d[1].0 + 2.0, d[2].0 + 2.0);
    let want = [(d[0].0 + 2.0, a), (a, b), (b, d[2].1 - 2.0)];
    let (mut app, dir) = opened_with("touching", &all_lists(&want, &[]));
    assert!(app.settings.gapless && app.applied.gapless);
    assert_times(&app.slices(), &want);
    app.set_start(1, Some(a + 1.0));
    assert_times(&app.slices()[..2], &[(want[0].0, a + 1.0), (a + 1.0, b)]);
    // A join and a split work as with cuts set by hand.
    app.join_with_previous(2);
    assert_times(&app.slices(), &[(want[0].0, a + 1.0), (a + 1.0, want[2].1)]);
    app.add_cut(b);
    assert_times(&app.slices(), &[(want[0].0, a + 1.0), (a + 1.0, b), (b, want[2].1)]);
    assert!(app.from_saved);
    // Finding again puts the person's choice about pauses back.
    app.find_cuts_again();
    assert!(!app.settings.gapless);
    assert_times(&app.slices(), &d);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_join_and_a_split_keep_the_saved_ends() {
    let want = saved_regions();
    let (mut app, dir) = opened_with("join", &all_lists(&want, &[]));
    app.join_with_previous(1);
    assert_times(&app.slices(), &[(want[0].0, want[1].1), want[2], want[3]]);
    let at = (want[3].0 + want[3].1) / 2.0;
    app.add_cut(at);
    assert_times(&app.slices(), &[(want[0].0, want[1].1), want[2], (want[3].0, at), (at, want[3].1)]);
    // A start that goes into the pause and back leaves the end before it.
    app.set_start(1, Some(want[0].1));
    app.set_start(1, Some(want[2].0));
    assert_times(&app.slices()[..1], &[(want[0].0, want[1].1)]);
    assert!(app.from_saved);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn cuts_that_do_not_fit_are_not_loaded() {
    let detected = demo_app().slices();
    let (app, dir) = opened_with("misfit", &lists(&[(1.0, 9000.0)], &[], SidecarChoice { cue: false, llc: false, markers: true }));
    assert_times(&app.slices(), &detected);
    assert!(matches!(app.cut_bar, Some(CutBar::Misfit)));
    assert!(!app.from_saved && !app.edited);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn lists_that_cannot_be_read_say_so() {
    let (app, dir) = opened_with("unreadable", &[("Side.cue".into(), "bought in Leipzig".into())]);
    assert!(matches!(app.cut_bar, Some(CutBar::Unreadable)));
    assert!(!app.from_saved);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_next_side_has_its_own_bar() {
    let d = demo_app().slices();
    let touching = [(d[0].0, d[1].0), (d[1].0, d[1].1)];
    let (mut app, dir) = opened_with("next", &all_lists(&touching, &[]));
    assert!(app.cut_bar.is_some() && app.settings.gapless);
    open_side(&mut app, &dir.join("Other.wav"));
    assert!(app.cut_bar.is_none() && !app.from_saved);
    // The saved cuts of one side do not choose the pauses of the next.
    assert!(!app.settings.gapless);
    assert_times(&app.slices(), &d);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_note_names_the_saved_cuts() {
    let (app, dir) = opened_with("note", &all_lists(&saved_regions(), &[]));
    let mut w = drawn(app, [1440.0, 900.0]);
    assert!(w.query_by_label("Replaces your saved cuts.").is_some());
    assert!(w.query_by_label("Replaces your hand-set cuts.").is_none());
    button(&w, "Split again").click();
    w.run_steps(3);
    assert!(!w.state().from_saved);
    assert!(w.query_by_label("Replaces your saved cuts.").is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_release_carried_on_names_the_saved_tracks_before_the_cue_sheet_does() {
    let dir = settings_folder("saved-cuts-release");
    let mut app = side_a_of_a_release(&dir);
    for (file, text) in lists(&saved_regions(), &["Cue 1", "Cue 2", "Cue 3", "Cue 4"], CUE_AND_MARKERS) {
        std::fs::write(dir.join(file.replace("Side", "Album Side B")), text).unwrap();
    }
    open_side(&mut app, &dir.join("Album Side B.wav"));
    assert_times(&app.slices(), &saved_regions());
    assert_eq!(chosen(&app).as_deref(), Some("B"));
    assert_eq!(app.titles, app.release_titles()[..4]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_split_in_a_pause_and_a_join_keep_the_saved_end() {
    let want = saved_regions();
    let (mut app, dir) = opened_with("pause-split", &all_lists(&want, &[]));
    let at = (want[0].1 + want[1].0) / 2.0;
    app.add_cut(at);
    app.join_with_previous(1);
    assert_times(&app.slices(), &want);
    // The new track joins the one after it instead.
    app.add_cut(at);
    app.join_with_previous(2);
    assert_times(&app.slices(), &[want[0], (at, want[1].1), want[2], want[3]]);
    app.undo();
    app.undo();
    // With "Keep" no end jumps.
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Keep").click();
    w.run_steps(3);
    let app = w.state_mut();
    let kept = app.slices();
    app.add_cut(at);
    app.join_with_previous(1);
    assert_times(&app.slices(), &kept);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Track 02 starts 1 ms after the end of track 01. Track 03 starts 10 ms before the end
/// of track 02.
fn nearly_touching() -> [(f64, f64); 3] {
    let d = demo_app().slices();
    let (a, b) = (d[1].0 + 2.0, d[2].0 + 2.0);
    [(d[0].0 + 2.0, a), (a + 0.001, b), (b - 0.01, d[2].1 - 2.0)]
}

#[test]
fn nearly_touching_tracks_stay_together_when_a_start_moves() {
    let want = nearly_touching();
    let (mut app, dir) = opened_with("near", &all_lists(&want, &[]));
    assert!(app.settings.gapless);
    // The load is exact. A track never runs into the next one.
    assert_times(&app.slices(), &[want[0], (want[1].0, want[2].0), want[2]]);
    app.set_start(1, Some(want[1].0 + 3.0));
    assert_eq!(app.slices()[0].1, want[1].0 + 3.0);
    app.type_start(2, &super::fmt_time(want[2].0 + 3.0));
    assert_eq!(app.slices()[1].1, app.slices()[2].0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_nearly_touching_flag_put_back_is_no_step() {
    let want = nearly_touching();
    let (app, dir) = opened_with("near-drag", &all_lists(&want, &[]));
    let mut w = drawn(app, [1440.0, 900.0]);
    let before = w.state().slices();
    let from = at(&w, before[1].0, true) + egui::vec2(8.0, 0.0);
    let away = from + egui::vec2(40.0, 0.0);
    drag(&mut w, from, away);
    assert_eq!(w.state().slices()[0].1, w.state().slices()[1].0, "the end follows");
    w.hover_at(from);
    w.run_steps(2);
    release(&mut w, from);
    assert_eq!(w.state().slices(), before);
    assert!(w.state_mut().history.undo().is_none(), "no step");
    drag(&mut w, from, away);
    release(&mut w, away);
    assert_eq!(w.state().slices()[0].1, w.state().slices()[1].0);
    w.state_mut().undo();
    assert_eq!(w.state().slices(), before);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Touching tracks: the file turns "Keep" on, while the person has "Leave out".
fn touching_lists() -> Vec<(String, String)> {
    let d = demo_app().slices();
    all_lists(&[(d[0].0, d[1].0), (d[1].0, d[1].1)], &[])
}

#[test]
fn a_new_detection_does_not_take_the_pauses_of_the_file() {
    let (mut app, dir) = opened_with("own-split", &touching_lists());
    app.redetect("Split again");
    assert!(!app.settings.gapless && !app.applied.gapless);
    app.undo();
    assert!(app.settings.gapless);
    // After Undo, the file still counts as the one that chose.
    app.split_into(5);
    assert!(!app.settings.gapless);
    app.undo();
    app.redo();
    assert!(!app.settings.gapless);
    open_side(&mut app, &dir.join("Other.wav"));
    assert!(!app.settings.gapless);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_click_on_pauses_counts_for_new_detections_and_the_next_side() {
    let (app, dir) = opened_with("own-click", &all_lists(&saved_regions(), &[]));
    let mut w = drawn(app, [1440.0, 900.0]);
    button(&w, "Keep").click();
    w.run_steps(3);
    let app = w.state_mut();
    app.find_cuts_again();
    assert!(app.settings.gapless);
    app.undo();
    app.redetect("Split again");
    assert!(app.settings.gapless);
    open_side(app, &dir.join("Other.wav"));
    assert!(app.settings.gapless);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn undo_of_a_click_on_pauses_gives_the_choice_back_to_the_file() {
    let (app, dir) = opened_with("own-undo", &touching_lists());
    let mut w = drawn(app, [1440.0, 900.0]);
    for name in ["Leave out", "Keep"] {
        button(&w, name).click();
        w.run_steps(3);
    }
    let app = w.state_mut();
    app.redetect("Split again");
    assert!(app.settings.gapless, "the person chose \"Keep\"");
    for _ in 0..3 {
        app.undo();
    }
    assert!(app.settings.gapless && app.from_saved);
    app.redetect("Split again");
    assert!(!app.settings.gapless);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn saved_cuts_have_no_track_count() {
    let (mut app, dir) = opened_with("count", &all_lists(&saved_regions(), &[]));
    let Some(CutBar::Swap(c)) = &app.cut_bar else { panic!("no swap bar") };
    let c = c.clone();
    app.split_into(7);
    app.use_saved_cuts(c);
    assert_eq!((app.settings.track_count, app.applied.track_count), (0, 0));
    assert!(app.missing_pauses().is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Saves the detected cuts with `first`, then moves a start and saves with `then`.
fn save_twice(name: &str, first: SidecarChoice, then: SidecarChoice) -> (SlicerApp, PathBuf) {
    let dir = settings_folder(&format!("saved-cuts-{name}"));
    let ctx = egui::Context::default();
    let mut app = saving_app(&dir);
    app.sidecar = first;
    app.save(&ctx, None);
    assert!(app.problem.is_none() && app.dialog.is_none());
    let at = app.slices()[1].0;
    app.set_start(1, Some(at + 1.0));
    app.sidecar = then;
    app.save(&ctx, None);
    assert!(app.dialog.is_none());
    (app, dir)
}

const CUE_ONLY: SidecarChoice = SidecarChoice { cue: true, llc: false, markers: false };
const LLC_ONLY: SidecarChoice = SidecarChoice { cue: false, llc: true, markers: false };

#[track_caller]
fn assert_problem(app: &SlicerApp, what: &str, fix: &str) {
    let p = app.problem.as_ref().expect("a problem");
    assert_eq!((p.what.as_str(), p.fix.as_str()), (what, fix));
}

#[test]
fn an_older_marker_list_with_other_cuts_is_a_problem() {
    let (mut app, dir) = save_twice("old-markers", CUE_AND_MARKERS, CUE_ONLY);
    assert_problem(&app, "Older marker list has other cuts", "Also choose RX marker list in the Save menu.");
    app.sidecar = CUE_AND_MARKERS;
    app.save(&egui::Context::default(), None);
    assert!(app.problem.is_none());
    // The same cuts in both lists are no problem.
    app.sidecar = CUE_ONLY;
    app.save(&egui::Context::default(), None);
    assert!(app.problem.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_older_cue_sheet_with_other_cuts_is_a_problem() {
    let (app, dir) = save_twice("old-cue", CUE_ONLY, LLC_ONLY);
    assert_problem(&app, "Older CUE sheet has other cuts", "Also choose CUE sheet in the Save menu.");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_last_end_goes_before_an_older_list() {
    let (mut app, dir) = save_twice("old-and-end", CUE_AND_MARKERS, CUE_AND_MARKERS);
    let last = app.slices().len() - 1;
    let end = app.slices()[last].1;
    app.set_end(last, Some(end - 1.0));
    app.set_start(1, Some(app.slices()[1].0 + 1.0));
    app.sidecar = CUE_ONLY;
    app.save(&egui::Context::default(), None);
    assert_problem(&app, "Last track's end not saved", "Also choose RX marker list in the Save menu.");
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ the bar for saved cuts

/// The side with saved cuts in a window, ready for the bar.
fn with_bar(name: &str, size: [f32; 2]) -> (Side, PathBuf) {
    let (app, dir) = opened_with(name, &all_lists(&saved_regions(), &[]));
    (drawn(app, size), dir)
}

fn shows(w: &Side, text: &str) -> bool {
    w.query_by_label(text).is_some()
}

fn click_button(w: &mut Side, name: &str) {
    button(w, name).click();
    w.run_steps(3);
}

#[test]
fn the_bar_swaps_between_saved_and_new_cuts() {
    let (mut w, dir) = with_bar("bar-swap", [1440.0, 900.0]);
    let app = w.state();
    let Some(CutBar::Swap(c)) = &app.cut_bar else { panic!("no swap bar") };
    let summary = crate::saved::summary(c, chrono::Local::now());
    assert!(shows(&w, "Saved cuts loaded") && shows(&w, &summary));
    let saved = w.state().slices();
    click_button(&mut w, "Find cuts again");
    let found = w.state().slices();
    assert_ne!(found, saved);
    assert!(shows(&w, "New cuts found") && shows(&w, &format!("{} tracks", found.len())));
    assert!(!shows(&w, "Saved cuts loaded"));
    click_button(&mut w, "Use saved cuts");
    assert_eq!(w.state().slices(), saved);
    assert!(shows(&w, "Saved cuts loaded"));
    ctrl(&mut w, egui::Key::Z);
    assert_eq!(w.state().slices(), found);
    assert!(shows(&w, "New cuts found"));
    ctrl(&mut w, egui::Key::Z);
    assert!(shows(&w, "Saved cuts loaded"));
    ctrl(&mut w, egui::Key::Y);
    assert!(shows(&w, "New cuts found"));
    // The count follows the tracks. One track is singular.
    let app = w.state_mut();
    while !app.cuts.is_empty() {
        app.join_with_previous(1);
    }
    w.run_steps(3);
    assert!(shows(&w, "1 track"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_bar_closes_and_stays_closed() {
    let (mut w, dir) = with_bar("bar-close", [1440.0, 900.0]);
    click_button(&mut w, "Find cuts again");
    let found = w.state().slices();
    click_button(&mut w, "Dismiss");
    assert!(w.state().cut_bar.is_none());
    assert!(!shows(&w, "New cuts found") && !shows(&w, "Use saved cuts"));
    assert_eq!(w.state().slices(), found);
    ctrl(&mut w, egui::Key::Z);
    assert!(w.state().from_saved);
    assert!(w.state().cut_bar.is_none() && !shows(&w, "Saved cuts loaded"));
    ctrl(&mut w, egui::Key::Y);
    assert!(w.state().cut_bar.is_none() && !shows(&w, "New cuts found"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn saving_closes_the_bar() {
    let (mut w, dir) = with_bar("bar-save", [1440.0, 900.0]);
    w.state_mut().save(&egui::Context::default(), None);
    w.run_steps(3);
    assert!(w.state().problem.is_none() && w.state().dialog.is_none());
    assert!(w.state().cut_bar.is_none() && !shows(&w, "Saved cuts loaded"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_save_that_reports_an_older_list_closes_the_bar() {
    let (mut app, dir) = opened_with("bar-older", &all_lists(&saved_regions(), &[]));
    app.sidecar = SidecarChoice { cue: true, llc: false, markers: false };
    let start = app.slices()[1].0;
    app.set_start(1, Some(start + 1.0));
    app.remember_file(&dir.join("Side.cue"));
    app.save(&egui::Context::default(), None);
    assert_eq!(app.problem.as_ref().map(|p| p.what.as_str()), Some("Older marker list has other cuts"));
    assert!(app.cut_bar.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_save_that_writes_no_cut_list_keeps_the_bar() {
    let (mut app, dir) = opened_with("bar-no-list", &all_lists(&saved_regions(), &[]));
    app.sidecar = SidecarChoice { cue: false, llc: false, markers: false };
    app.save_faults_too = true;
    app.save(&egui::Context::default(), None);
    assert!(app.cut_bar.is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_problem_goes_before_the_bar() {
    let (mut w, dir) = with_bar("bar-problem", [1440.0, 900.0]);
    w.state_mut().report(About::Open, "Can't open Side B.opus", "This format needs ffmpeg, a free helper program.");
    w.run_steps(3);
    assert!(shows(&w, "Can't open Side B.opus"));
    assert!(!shows(&w, "Saved cuts loaded") && !shows(&w, "Find cuts again"));
    click_button(&mut w, "Dismiss");
    assert!(!shows(&w, "Can't open Side B.opus"));
    assert!(shows(&w, "Saved cuts loaded") && shows(&w, "Find cuts again"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_bar_for_unusable_lists_has_no_swap_button() {
    let markers = SidecarChoice { cue: false, llc: false, markers: true };
    for (name, files, text) in [
        ("bar-misfit", lists(&[(1.0, 9000.0)], &[], markers), "Saved cuts don't fit this recording"),
        ("bar-unreadable", vec![("Side.cue".into(), "bought in Leipzig".into())], "Can't read saved cuts"),
    ] {
        let (app, dir) = opened_with(name, &files);
        let w = drawn(app, [1440.0, 900.0]);
        assert!(shows(&w, text) && shows(&w, "Dismiss"), "{text}");
        assert!(!shows(&w, "Find cuts again") && !shows(&w, "Use saved cuts"), "{text}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn the_cut_bar_fits_at_640_by_400() {
    let size = [640.0 + 2.0 * EDGE_PAD, 400.0 + 2.0 * EDGE_PAD];
    let (mut app, dir) = opened_with("bar-small", &all_lists(&saved_regions(), &[]));
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
    for name in ["Find cuts again", "Use saved cuts"] {
        let w = drawn(app, size);
        controls_are_inside(&w, size, name);
        texts_are_whole(&w, name);
        for label in [name, "Dismiss"] {
            let r = button(&w, label).rect();
            assert!(window.contains_rect(r), "{label}: {r:?}");
        }
        let wave = w.get_by_label("Waveform").rect().height() - 22.0;
        assert!(wave >= 60.0, "{wave}");
        app = taken(w);
        app.find_cuts_again();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_narrow_bar_cuts_its_text_and_keeps_its_buttons() {
    let size = [330.0, 100.0];
    let mut w = Harness::builder().with_size(size).with_context_setup(crate::ui::theme::apply).build_ui(|ui| {
        let actions = [("Find cuts again", "Find the pauses with the split settings")];
        crate::ui::widgets::notice_bar(ui, "Saved cuts loaded", "24 tracks, Dec 24, 2025", &actions);
    });
    w.run_steps(3);
    for name in ["Find cuts again", "Dismiss"] {
        let r = w.get_by_label(name).rect();
        assert!(r.left() >= 0.0 && r.right() <= size[0], "{name}: {r:?}");
    }
    assert!(w.get_by_label("Saved cuts loaded").rect().right() <= w.get_by_label("Find cuts again").rect().left());
}

#[test]
fn the_bar_works_from_the_keyboard() {
    let (mut w, dir) = with_bar("bar-keys", [1440.0, 900.0]);
    button(&w, "Find cuts again").focus();
    w.run_steps(3);
    press(&mut w, egui::Key::Enter);
    assert!(shows(&w, "New cuts found"));
    assert_eq!(focused(&w), ["Use saved cuts"]);
    press(&mut w, egui::Key::Enter);
    assert!(shows(&w, "Saved cuts loaded"));
    assert_eq!(focused(&w), ["Find cuts again"]);
    press(&mut w, egui::Key::Tab);
    assert_eq!(focused(&w), ["Dismiss"]);
    press(&mut w, egui::Key::Enter);
    assert!(w.state().cut_bar.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_time_being_typed_applies_before_the_bar_acts() {
    let (mut w, dir) = with_bar("bar-typed", [1440.0, 900.0]);
    let saved = w.state().slices();
    let start = saved[1].0;
    let field = w.get_by_label("Start of track 2").rect().center();
    click(&mut w, field, egui::PointerButton::Primary);
    w.run_steps(3);
    ctrl(&mut w, egui::Key::A);
    w.get_by_label("Start of track 2").type_text(&format!("{}", start + 1.0));
    w.run_steps(2);
    let find = button(&w, "Find cuts again").rect().center();
    click(&mut w, find, egui::PointerButton::Primary);
    w.run_steps(3);
    // The typed start went to the saved cuts, not to the new ones.
    assert_eq!(w.state().slices(), demo_app().slices());
    w.state_mut().undo();
    assert!((w.state().slices()[1].0 - (start + 1.0)).abs() < 0.001);
    assert!(w.state().from_saved);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn opening_saved_cuts_says_only_what_the_bar_does_not() {
    let (app, dir) = opened_with("bar-toast-none", &lists(&saved_regions(), &[], CUE_AND_MARKERS));
    assert!(app.toast.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
    let mut files = all_lists(&saved_regions(), &[]);
    files.push(("Side-faults.txt".into(), crate::faults::list_text(&[crate::faults::Fault::manual(20.0, 21.0)])));
    let (app, dir) = opened_with("bar-toast", &files);
    assert_eq!(toast_text(&app), "4 names · 1 fault");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_titles_note_names_the_saved_cuts() {
    let (mut app, dir) = opened_with("bar-titles-note", &all_lists(&saved_regions(), &[]));
    app.set_release(super::titles::demo_release(&[5]));
    app.tool = Some(Tool::Titles);
    let w = drawn(app, [1440.0, 900.0]);
    assert!(shows(&w, "Split into 5") && shows(&w, "Replaces your saved cuts."));
    assert!(!shows(&w, "Replaces your hand-set cuts."));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reset_with_everything_at_its_default_is_no_step_for_saved_cuts() {
    let (app, dir) = opened_with("bar-reset", &all_lists(&saved_regions(), &[]));
    let mut w = drawn(app, [1440.0, 900.0]);
    click_button(&mut w, "Reset");
    assert!(w.state_mut().history.undo().is_none(), "no step");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_screenshot_state_shows_the_bar() {
    let mut app = SlicerApp::fresh(None);
    app.show_states("saved-cuts");
    assert!(app.from_saved && app.history.undo().is_none());
    let w = drawn(app, [1440.0, 900.0]);
    assert!(shows(&w, "Saved cuts loaded") && shows(&w, "5 tracks, Dec 24"));
}

#[test]
fn the_bar_rests_while_another_side_opens() {
    let (mut w, dir) = with_bar("bar-opening", [1440.0, 900.0]);
    on_its_way(w.state_mut(), &dir.join("Other.wav"));
    w.run_steps(3);
    assert!(disabled(&w, "Find cuts again") && disabled(&w, "Dismiss"));
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ a split in a pause

/// Loaded cuts, or the detected ones, each with a wide pause before track 02.
fn wide_pause(name: &str, loaded: bool) -> (SlicerApp, PathBuf, Vec<(f64, f64)>) {
    let files = if loaded { all_lists(&saved_regions(), &["A", "B", "C", "D"]) } else { Vec::new() };
    let (mut app, dir) = opened_with(name, &files);
    if !loaded {
        app.cuts[0].pause = Some(app.cuts[0].pos - 5.0);
        app.titles = ["A", "B", "C", "D", "E"].map(String::from).to_vec();
        app.history.reset(app.doc());
    }
    let before = app.slices();
    assert!(before[1].0 - before[0].1 > 3.0, "{before:?}");
    (app, dir, before)
}

#[test]
fn a_split_in_a_pause_reaches_to_the_next_start_and_opens_again() {
    for loaded in [true, false] {
        // Just before the pause, just in it, and far in it.
        for (i, after) in [-0.1, 0.35, 2.0].into_iter().enumerate() {
            let (mut app, dir, before) = wide_pause(&format!("in-pause-{loaded}-{i}"), loaded);
            let at = app.cuts[0].gap_start() + after;
            app.add_cut(at);
            let split = app.slices();
            assert_eq!(split.len(), before.len() + 1);
            assert_eq!(split[1], (at, before[1].0), "{loaded} {after}");
            assert_times(&split[2..], &before[1..]);
            app.titles[1] = "New".into();
            for file in ["Side.cue", "Side.txt", "Side-tracks.txt"] {
                app.remember_file(&dir.join(file));
            }
            app.save(&egui::Context::default(), None);
            assert!(app.problem.is_none() && app.dialog.is_none());
            let mut again = demo_app();
            open_side(&mut again, &dir.join("Side.wav"));
            assert!(again.from_saved);
            assert_times(&again.slices(), &split);
            assert_eq!(again.titles, app.titles);
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}

#[test]
fn a_split_in_a_pause_and_each_join_give_the_ends_back() {
    for loaded in [true, false] {
        let (mut app, dir, before) = wide_pause(&format!("in-pause-join-{loaded}"), loaded);
        let at = app.cuts[0].gap_start() + 2.0;
        app.add_cut(at);
        let split = app.slices();
        app.join_with_previous(1);
        assert_times(&app.slices(), &before);
        app.undo();
        assert_eq!(app.slices(), split);
        app.undo();
        assert_eq!(app.slices(), before);
        app.redo();
        assert_eq!(app.slices(), split);
        app.join_with_previous(2);
        assert_eq!(app.slices()[1], (at, before[1].1));
        assert_times(&app.slices()[2..], &before[2..]);
        app.undo();
        // Two splits in one pause, joined with each other: the rest of the pause is one track.
        app.add_cut(at + 1.0);
        assert_eq!(app.slices()[1..3], [(at, at + 1.0), (at + 1.0, before[1].0)]);
        app.join_with_previous(2);
        assert_eq!(app.slices(), split);
        app.join_with_previous(1);
        assert_times(&app.slices(), &before);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn an_end_set_by_hand_survives_a_split_after_it_and_a_join() {
    for loaded in [true, false] {
        let (mut app, dir, before) = wide_pause(&format!("in-pause-hand-{loaded}"), loaded);
        let end = before[0].1 - 3.0;
        app.set_end(0, Some(end));
        app.record("End moved");
        let at = app.cuts[0].gap_start() + 2.0;
        for gapless in [false, true] {
            app.settings.gapless = gapless;
            app.follow_pauses();
            app.add_cut(at);
            assert_eq!(app.slices()[..2], [(before[0].0, end), (at, before[1].0)]);
            app.join_with_previous(1);
            assert_eq!(app.slices()[0], (before[0].0, end), "{loaded} {gapless}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn pauses_keep_and_leave_out_a_split_in_a_pause() {
    for loaded in [true, false] {
        for keep_first in [false, true] {
            let (app, dir, before) = wide_pause(&format!("in-pause-keep-{loaded}-{keep_first}"), loaded);
            let at = app.cuts[0].gap_start() + 2.0;
            let mut w = drawn(app, [1440.0, 900.0]);
            if keep_first {
                click_button(&mut w, "Keep");
            }
            w.state_mut().add_cut(at);
            w.run_steps(3);
            let split = w.state().slices();
            click_button(&mut w, "Keep");
            let kept = w.state().slices();
            for pair in kept.windows(2) {
                assert!((pair[0].1 - pair[1].0).abs() < 1e-6, "{loaded} {keep_first}: {kept:?}");
            }
            // With "Keep", the end follows the next start.
            let next = kept[2].0;
            w.state_mut().set_start(2, Some(next + 1.0));
            assert_eq!(w.state().slices()[1].1, next + 1.0);
            w.state_mut().set_start(2, Some(next));
            for name in ["Leave out", "Reset"] {
                click_button(&mut w, "Keep");
                click_button(&mut w, name);
                let out = w.state().slices();
                assert_eq!(out[1], (at, before[1].0), "{loaded} {keep_first} {name}");
                assert_times(&out[2..], &before[1..]);
                if loaded {
                    assert_times(&out[..1], &before[..1]);
                }
                if !keep_first {
                    assert_times(&out, &split);
                }
            }
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}

#[test]
fn the_rest_of_a_pause_follows_the_next_start() {
    for loaded in [true, false] {
        let (mut app, dir, before) = wide_pause(&format!("in-pause-next-{loaded}"), loaded);
        let at = app.cuts[0].gap_start() + 2.0;
        app.add_cut(at);
        let split = app.slices();
        for by in [1.0, -0.5, 0.0] {
            app.set_start(2, Some(before[1].0 + by));
            assert_eq!(app.slices()[1], (at, before[1].0 + by));
        }
        assert_eq!(app.slices(), split);
        app.record_drag("Start flag of track 03 moved");
        app.undo();
        assert_eq!(app.slices(), before, "a flag put back is no step");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn a_split_never_makes_a_track_that_is_too_short() {
    for loaded in [true, false] {
        let (mut app, dir, before) = wide_pause(&format!("in-pause-short-{loaded}"), loaded);
        let last = before.len() - 1;
        for at in [before[0].0 + 0.15, before[1].0 - 0.15, before[1].0 + 0.15, before[last].1 - 0.15] {
            app.add_cut(at);
            assert_eq!(app.slices(), before, "{at}");
            assert!(!app.history.can_undo());
        }
        // After an end that was set by hand, the last track goes on to the end of the side.
        app.set_end(last, Some(before[last].1 - 3.0));
        app.add_cut(before[last].1 - 1.0);
        let split = app.slices();
        assert_eq!(split[last], (before[last].0, before[last].1 - 3.0));
        assert_eq!(split[last + 1], (before[last].1 - 1.0, before[last].1));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

// ------------------------------------------------------------------ lists that will not load again

const WONT_LOAD: (&str, &str) = ("Saved cuts won't load again", "Make every track at least 0.2 s long.");

#[test]
fn save_says_that_lists_with_a_tiny_track_will_not_load() {
    let ctx = egui::Context::default();
    let dir = settings_folder("saved-cuts-tiny");
    for choice in [CUE_AND_MARKERS, CUE_ONLY, SidecarChoice { cue: false, llc: false, markers: true }] {
        let mut app = saving_app(&dir);
        app.sidecar = choice;
        let start = app.slices()[1].0;
        app.set_end(1, Some(start + 0.05));
        app.save(&ctx, None);
        assert!(app.dialog.is_none());
        assert_problem(&app, WONT_LOAD.0, WONT_LOAD.1);
        // The person makes the track longer and saves again.
        app.set_end(1, Some(start + 5.0));
        app.save(&ctx, None);
        assert!(app.problem.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn what_was_not_saved_goes_before_lists_that_will_not_load() {
    let dir = settings_folder("saved-cuts-tiny-order");
    let mut app = saving_app(&dir);
    app.sidecar = CUE_ONLY;
    let (start, last) = (app.slices()[1].0, app.slices().len() - 1);
    app.set_end(1, Some(start + 0.05));
    let end = app.slices()[last].1;
    app.set_end(last, Some(end - 1.0));
    app.titles[0] = "Two\nlines".into();
    let save_and_say = |app: &mut SlicerApp, what: &str, fix: &str| {
        app.save(&egui::Context::default(), None);
        assert_problem(app, what, fix);
    };
    save_and_say(&mut app, "Last track's end not saved", "Also choose RX marker list in the Save menu.");
    app.set_end(last, None);
    save_and_say(&mut app, "Title of track 1 not saved", "Type it again without a line break.");
    app.titles[0] = "One line".into();
    save_and_say(&mut app, WONT_LOAD.0, WONT_LOAD.1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_old_list_that_does_not_fit_is_not_blamed_on_the_tracks() {
    let dir = settings_folder("saved-cuts-tiny-old");
    std::fs::write(dir.join("Side A.txt"), crate::export::rx_marker_text(&[(0.0, 9000.0)])).unwrap();
    let mut app = saving_app(&dir);
    app.sidecar = LLC_ONLY;
    app.save(&egui::Context::default(), None);
    assert!(app.problem.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ marks of saved cuts

#[test]
fn check_start_survives_saving_and_opening() {
    let d = demo_app().slices();
    // Track 02 starts where detection puts it, track 03 as a CUE sheet rounds it, track 04 elsewhere.
    let want = [d[0], d[1], (d[2].0 - 0.013, d[2].1), (d[3].0 + 0.5, d[3].1), d[4]];
    let (mut app, dir) = opened_with("marks", &all_lists(&want, &[]));
    let found = demo_app().cuts;
    let marks = |app: &SlicerApp| app.cuts.iter().map(|c| (c.manual, c.confidence)).collect::<Vec<_>>();
    let opened = marks(&app);
    let expected: Vec<(bool, f32)> = found.iter().enumerate().map(|(i, c)| if i == 2 { (true, 1.0) } else { (false, c.confidence) }).collect();
    assert_eq!(opened, expected);
    assert!(app.edited && app.from_saved);
    // The same marks come back, whatever the settings find in between.
    let Some(CutBar::Swap(c)) = &app.cut_bar else { panic!("no swap bar") };
    let c = c.clone();
    app.settings.pre_roll = 1.0;
    app.settings.track_count = 3;
    app.find_cuts_again();
    app.use_saved_cuts(c);
    assert_eq!(marks(&app), opened);
    // A start that moves is set by hand.
    app.type_start(1, &super::fmt_time(want[1].0 + 1.0));
    assert!(app.cuts[0].manual);
    app.undo();
    assert!(!app.cuts[0].manual);
    // The next side has no part in it.
    open_side(&mut app, &dir.join("Other.wav"));
    assert_eq!(marks(&app), found.iter().map(|c| (false, c.confidence)).collect::<Vec<_>>());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_unclear_saved_start_shows_check_start() {
    let dir = settings_folder("saved-cuts-unclear");
    let d = demo_app().slices();
    for (file, text) in all_lists(&d, &[]) {
        std::fs::write(dir.join(file), text).unwrap();
    }
    let mut app = demo_app();
    open_side(&mut app, &dir.join("Side.wav"));
    // The pauses of the demo side are all clear, so one mark is made unclear.
    app.found_starts[1].1 = 0.4;
    let Some(CutBar::Swap(c)) = &app.cut_bar else { panic!("no swap bar") };
    app.use_saved_cuts(c.clone());
    assert_eq!(app.unsure_start(2), Some(0.4));
    let w = drawn(app, [1440.0, 900.0]);
    assert!(shows(&w, "Check start of track 3"));
    std::fs::remove_dir_all(&dir).unwrap();
}

// ------------------------------------------------------------------ titles and album after Save

#[test]
fn read_from_file_after_a_save_does_not_shift_titles() {
    let regions = saved_regions();
    let (mut app, dir) = opened_with("cue-titles-saved", &lists(&regions, &["A", "B", "C", "D"], CUE_AND_MARKERS));
    app.add_cut((regions[0].0 + regions[0].1) / 2.0);
    let titles = ["A", "Track 02", "B", "C", "D"];
    assert_eq!(app.titles, titles);
    for file in ["Side.cue", "Side.txt"] {
        app.remember_file(&dir.join(file));
    }
    app.save(&egui::Context::default(), None);
    assert!(app.problem.is_none() && app.dialog.is_none());
    app.load_names_from_side();
    assert_eq!(app.titles, titles);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_release_carried_on_leaves_the_album_of_the_cue_sheet() {
    let dir = settings_folder("saved-cuts-release-album");
    let mut app = side_a_of_a_release(&dir);
    for (file, text) in lists(&saved_regions(), &[], CUE_AND_MARKERS) {
        std::fs::write(dir.join(file.replace("Side", "Album Side B")), text).unwrap();
    }
    let release = app.album.clone();
    open_side(&mut app, &dir.join("Album Side B.wav"));
    assert_eq!(chosen(&app).as_deref(), Some("B"));
    assert_eq!(app.album, ALBUM);
    app.undo();
    assert_eq!(app.album, ALBUM);
    // Without a CUE sheet the release gives the album.
    std::fs::remove_file(dir.join("Album Side B.cue")).unwrap();
    let mut app = side_a_of_a_release(&dir);
    open_side(&mut app, &dir.join("Album Side B.wav"));
    assert_eq!(app.album, release);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_release_carried_on_replaces_an_album_that_is_only_the_file_name() {
    for stem in ["Album Side B", "Artist - Album - Side B"] {
        let dir = settings_folder("saved-cuts-release-stem");
        let mut app = side_a_of_a_release(&dir);
        open_side(&mut app, &dir.join(format!("{}.wav", stem.replace("Side B", "Side A"))));
        app.choose_release_side("A".into());
        let release = app.album.clone();
        // What a command line run writes: the album is the file name.
        let side = dir.join(format!("{stem}.wav"));
        crate::export::write_sidecars(&side, stem, &slices_of(&saved_regions(), &[]), CUE_AND_MARKERS).unwrap();
        open_side(&mut app, &side);
        assert_eq!(chosen(&app).as_deref(), Some("B"));
        assert!(app.from_saved);
        assert_eq!(app.album, release);
        app.undo();
        assert_eq!(app.album, stem);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

// ------------------------------------------------------------------ quiet until a setting changes

#[test]
fn the_bar_rests_while_a_flag_is_dragged() {
    let (mut w, dir) = with_bar("bar-drag", [1440.0, 900.0]);
    let from = at(&w, w.state().slices()[1].0, true) + egui::vec2(8.0, 0.0);
    let to = from + egui::vec2(20.0, 0.0);
    drag(&mut w, from, to);
    assert!(disabled(&w, "Find cuts again") && disabled(&w, "Dismiss"));
    release(&mut w, to);
    assert!(!disabled(&w, "Find cuts again") && !disabled(&w, "Dismiss"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Whether "Split again" has the primary fill.
fn split_is_blue(w: &mut Side) -> bool {
    w.run_steps(3);
    let r = button(w, "Split again").rect();
    w.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(q) if q.fill == color::PRIMARY && r.contains(q.rect.center())))
}

#[test]
fn split_again_is_blue_only_after_a_split_setting_changed() {
    for loaded in [true, false] {
        let (mut app, dir, _) = wide_pause(&format!("quiet-split-{loaded}"), loaded);
        if !loaded {
            split_third(&mut app);
        }
        let note = if loaded { "Replaces your saved cuts." } else { NOTE };
        let dot = if loaded { None } else { Some(Dot::Changed) };
        let mut w = drawn(app, [1440.0, 900.0]);
        assert!(!split_is_blue(&mut w), "{loaded}");
        assert!(!disabled(&w, "Split again") && shows(&w, note));
        assert_eq!(w.state().tool_dot(Tool::Split), dot);
        // "Pauses" acts at once, so it asks for no split.
        click_button(&mut w, "Keep");
        assert!(!split_is_blue(&mut w));
        assert_eq!(w.state().tool_dot(Tool::Split), dot);
        w.state_mut().settings.sensitivity += 0.1;
        assert!(split_is_blue(&mut w));
        assert!(!disabled(&w, "Split again") && shows(&w, note));
        assert_eq!(w.state().tool_dot(Tool::Split), Some(Dot::Changed));
        w.state_mut().settings.sensitivity = w.state().applied.sensitivity;
        assert!(!split_is_blue(&mut w));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
