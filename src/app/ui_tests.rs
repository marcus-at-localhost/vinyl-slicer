//! Tests of the window itself: it is drawn by egui_kittest, without a real window, sound
//! device, network or saved settings, and driven through its accessible labels.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::{Loaded, Peaks, SlicerApp, Spectro};
use crate::export::Format;
use crate::{audio, detect, faults};

/// A window with the analysed demo side, as after loading a file.
pub(super) fn demo_app() -> SlicerApp {
    let mut app = SlicerApp::fresh(None);
    let a = audio::demo();
    let spectro = Spectro::build(&a);
    app.set_loaded(Loaded { peaks: Peaks::build(&a), analysis: detect::analyse(&a), spectro, audio: a });
    app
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
