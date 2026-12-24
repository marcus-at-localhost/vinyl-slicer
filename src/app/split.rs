//! The Split panel: how the pauses are found, how much of them is kept, and Split again.
//! The settings keep the units of `crate::detect`; the sliders convert at the edge.

use std::sync::{Arc, Weak};

use eframe::egui::Ui;

use super::SlicerApp;
use super::frame::Tool;
use crate::audio::AudioData;
use crate::detect::Settings;
use crate::ui::icons;
use crate::ui::widgets::{self as w, Kind, Scale, SliderSpec};

/// A slider and the setting it shows.
struct Setting {
    slider: SliderSpec,
    /// The history step of one gesture on it.
    step: &'static str,
    read: fn(&Settings) -> f64,
    write: fn(&mut Settings, f64),
}

fn seconds(v: f64) -> String {
    format!("{v:.2} s")
}

const FINDING: [Setting; 4] = [
    Setting {
        slider: SliderSpec {
            label: "Track count",
            min: 0.0,
            max: 60.0,
            step: 1.0,
            default: 0.0,
            scale: Scale::Linear,
            show: |v| if v == 0.0 { "Auto".into() } else { format!("{v:.0}") },
            tip: "Cuts for exactly this many tracks; Auto counts them",
        },
        step: "Track count changed",
        read: |s| f64::from(s.track_count),
        write: |s, v| s.track_count = v.round() as u32,
    },
    Setting {
        slider: SliderSpec {
            label: "Sensitivity",
            min: 5.0,
            max: 75.0,
            step: 1.0,
            default: 30.0,
            scale: Scale::Linear,
            show: |v| format!("{v:.0} %"),
            tip: "Higher finds noisier pauses, and more wrong ones",
        },
        step: "Sensitivity changed",
        read: |s| f64::from(s.sensitivity) * 100.0,
        write: |s, v| s.sensitivity = (v / 100.0) as f32,
    },
    Setting {
        slider: SliderSpec {
            label: "Shortest pause",
            min: 0.25,
            max: 5.0,
            step: 0.05,
            default: 0.8,
            scale: Scale::Log,
            show: seconds,
            tip: "The shortest silence that counts as a pause",
        },
        step: "Shortest pause changed",
        read: |s| f64::from(s.min_gap),
        write: |s, v| s.min_gap = v as f32,
    },
    Setting {
        slider: SliderSpec {
            label: "Shortest track",
            min: 5.0,
            max: 240.0,
            step: 1.0,
            default: 20.0,
            scale: Scale::Log,
            show: |v| format!("{v:.0} s"),
            tip: "No track is made shorter than this",
        },
        step: "Shortest track changed",
        read: |s| f64::from(s.min_track),
        write: |s, v| s.min_track = v as f32,
    },
];

const ROLLS: [Setting; 2] = [
    Setting {
        slider: SliderSpec {
            label: "Pre-roll",
            min: 0.0,
            max: 2.0,
            step: 0.05,
            default: 0.3,
            scale: Scale::Linear,
            show: seconds,
            tip: "Pause kept before the first sound of a track",
        },
        step: "Pre-roll changed",
        read: |s| f64::from(s.pre_roll),
        write: |s, v| s.pre_roll = v as f32,
    },
    Setting {
        slider: SliderSpec {
            label: "Post-roll",
            min: 0.0,
            max: 4.0,
            step: 0.05,
            default: 0.5,
            scale: Scale::Linear,
            show: seconds,
            tip: "Pause kept after a track fades out",
        },
        step: "Post-roll changed",
        read: |s| f64::from(s.post_roll),
        write: |s, v| s.post_roll = v as f32,
    },
];

/// Titles and, for each of their tracks, where it starts.
pub(super) type Titled = (Vec<String>, Vec<f64>);

/// What the latest step of a split slider started from and led to. Only the next step
/// of the same gesture on the same side reads it (see `gesture_base`), so it is never
/// cleared.
pub(super) struct Gesture {
    slider: &'static str,
    side: Weak<AudioData>,
    before: Titled,
    after: Titled,
}

impl SlicerApp {
    /// The icons of the panel's header.
    pub(super) fn split_icons(&mut self, ui: &mut Ui) {
        if w::icon_button(ui, icons::RESET, "Reset", "Reset the split settings", None).clicked() {
            const STEP: &str = "Split settings reset";
            self.settings = Settings::default();
            // "Reset" is the person's choice, also for "Pauses".
            self.own_gapless = None;
            self.follow_pauses();
            self.settle_detection(STEP);
            self.record(STEP);
        }
    }

    pub(super) fn split_panel(&mut self, ui: &mut Ui) {
        self.panel_with_action(ui, Tool::Split, Self::split_settings, Self::split_action);
    }

    fn split_settings(&mut self, ui: &mut Ui) -> bool {
        w::section(ui, true, None, |ui| {
            for setting in &FINDING {
                self.setting_slider(ui, setting);
            }
            if let Some((found, wanted)) = self.missing_pauses() {
                let what = format!("{found} of {wanted} pauses found");
                w::problem(ui, &what, "Double-click the waveform to add a cut.");
            }
        });
        w::section(ui, false, None, |ui| {
            let options = [(false, "Leave out", "Pauses belong to no track"), (true, "Keep", "Each pause stays on the track before it")];
            if w::segmented(ui, "Pauses", &mut self.settings.gapless, &options) {
                self.own_gapless = None;
                self.follow_pauses();
                self.record(if self.settings.gapless { "Pauses kept" } else { "Pauses left out" });
            }
            for setting in &ROLLS {
                self.setting_slider(ui, setting);
            }
        });
        w::section(ui, false, None, |ui| {
            w::checkbox(ui, &mut self.level_on, "Level and threshold", "Level curve and threshold on the waveform", None);
        });
        true
    }

    fn split_action(&mut self, ui: &mut Ui) {
        // Without hand-set cuts, each changed setting splits at once. With them, the
        // setting waits, and a new split replaces the cuts.
        if self.from_saved {
            w::note(ui, "Replaces your saved cuts.");
        } else if self.edited {
            w::note(ui, "Replaces your hand-set cuts.");
        }
        let why = (!self.edited).then_some("Already split with these settings");
        // Blue only when a new split has something new to do.
        let kind = if self.split_waits() { Kind::Primary } else { Kind::Secondary };
        if w::button_wide(ui, kind, "Split again", "Find the pauses with these settings", why).clicked() {
            self.redetect("Split again");
        }
    }

    /// One gesture on the slider is one step, whether it splits again at once or, with
    /// hand-set cuts, waits for "Split again".
    fn setting_slider(&mut self, ui: &mut Ui, setting: &Setting) {
        let mut value = (setting.read)(&self.settings);
        let slid = w::slider(ui, &setting.slider, &mut value, None);
        if slid.began {
            self.history.seal();
        }
        if slid.changed {
            (setting.write)(&mut self.settings, value);
            self.split_with_slider(setting, slid.began);
            let doc = self.doc();
            self.history.coalesce(doc, setting.step);
        }
        if slid.finished {
            self.history.seal();
        }
    }

    /// A slider passes other track counts on its way, so each step of one gesture
    /// starts from the titles there were before it.
    fn split_with_slider(&mut self, setting: &Setting, began: bool) {
        let slider = setting.slider.label;
        let side = self.audio.as_ref().map(Arc::downgrade).unwrap_or_default();
        let base = self.gesture_base(slider, &side, began);
        self.settle_detection_from(setting.step, Some(&base));
        let after = (self.titles.clone(), self.track_starts());
        self.split_gesture = Some(Gesture { slider, side, before: base, after });
    }

    /// The titles and starts from before the gesture, while this step continues it (the
    /// slider says so) and nothing else has changed them since the step before; else
    /// those of now.
    fn gesture_base(&self, slider: &str, side: &Weak<AudioData>, began: bool) -> Titled {
        let now = (self.titles.clone(), self.track_starts());
        match &self.split_gesture {
            Some(g) if !began && g.slider == slider && g.side.ptr_eq(side) && g.after == now => g.before.clone(),
            _ => now,
        }
    }
}
