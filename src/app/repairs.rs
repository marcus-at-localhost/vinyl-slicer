//! Faults (skips) in the window: "Find skips", the "Skip repair" group of the
//! inspector with the list and the selected fault, listening (from 5 s before, or
//! looped with the fault left out) and the fault list beside the side. The regions
//! themselves, the search and the file format are in `crate::faults`; the brackets in
//! the waveform are drawn and dragged in `wave`.

use std::sync::{Arc, Mutex};

use eframe::egui::{self, Align2, CornerRadius, DragValue, Id, RichText, Sense, Stroke, Ui, UiBuilder, Vec2};

use super::{SlicerApp, fmt_ms};
use crate::faults::{self, Fault, Kind};
use crate::ui::icons;
use crate::ui::theme::{self, alpha, color, metric, space};
use crate::ui::widgets::{self as w, Tone};

/// Progress (0..1) of "Find skips" and its result.
pub(super) type FaultSlot = Arc<Mutex<(f32, Option<Vec<Fault>>)>>;

/// How long before a fault listening starts, and how much around it is looped.
pub(super) const LEAD_IN: f64 = 5.0;
const LOOP_AROUND: f64 = 4.0;
/// The shortest fault (seconds).
const MIN_LEN: f64 = 0.005;

/// A fault being listened to: as it is (`fixed` false) or looped without it.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Audition {
    pub fault: usize,
    pub fixed: bool,
}

const CROSSFADE_TIP: &str = "Blends the end of the audio before and the start of the audio after the left-out part over this time. \
    A skip plays the same groove again, so both sides match and 5–20 ms hide the small step at the join without smearing anything. \
    A part marked by hand (e.g. a jump forward, music missing) joins two unrelated places; it is blended at equal power, and 10–30 ms soften the jump. \
    0 ms is a hard, sample-exact cut: nothing but the left-out part changes.";

impl SlicerApp {
    // ------------------------------------------------------------------ operations

    pub(super) fn start_find_skips(&mut self) {
        let Some(a) = self.audio.clone() else { return };
        let slot: FaultSlot = Arc::new(Mutex::new((0.0, None)));
        let out = slot.clone();
        std::thread::spawn(move || {
            let p = out.clone();
            let found = faults::find_faults(&a, &move |x| p.lock().unwrap().0 = x);
            out.lock().unwrap().1 = Some(found);
        });
        self.fault_job = Some(slot);
        self.faults_msg = None;
        self.status = "Looking for skips …".into();
    }

    /// Takes the result of "Find skips", ends a finished audition and tells the player
    /// which parts to jump over. Called every frame.
    pub(super) fn poll_faults(&mut self) {
        let done = self.fault_job.as_ref().and_then(|s| s.lock().unwrap().1.take());
        if let Some(found) = done {
            self.fault_job = None;
            let before = self.faults.len();
            let mut added = 0;
            let mut new_thumps = 0;
            for f in found {
                // A part already marked (by hand or an earlier search) stays as it is.
                if self.faults.iter().any(|g| f.start < g.end && f.end > g.start) {
                    continue;
                }
                if matches!(f.kind, Kind::Thump { .. }) {
                    new_thumps += 1;
                }
                self.insert_fault(f);
                added += 1;
            }
            let thumps = new_thumps;
            let skips = added - thumps;
            let msg = match (added, before) {
                (0, 0) => "No skips or thumps found. A jump forward without a knock leaves no trace – mark it by hand (Shift+drag).".to_string(),
                (0, _) => "Nothing new found; the marked parts stay as they are.".to_string(),
                _ => {
                    let mut parts = Vec::new();
                    if skips > 0 {
                        parts.push(format!("{skips} skip{} marked for leaving out", if skips == 1 { "" } else { "s" }));
                    }
                    if thumps > 0 {
                        parts.push(format!("{thumps} thump{} only marked (listen whether music is missing)", if thumps == 1 { "" } else { "s" }));
                    }
                    format!("{}. Listen to each before exporting.", parts.join(", "))
                }
            };
            self.status = msg.clone();
            self.faults_msg = Some(Ok(msg));
            if added > 0 {
                self.record(format!("Skips and thumps found ({added})"));
                if self.selected_fault.is_none() {
                    self.select_fault(Some(0), true);
                }
            }
        }

        if let Some(a) = self.audio.clone() {
            let list: Vec<Fault> = self
                .faults
                .iter()
                .enumerate()
                .filter_map(|(i, f)| {
                    let on = match self.audition {
                        Some(au) if au.fault == i => au.fixed,
                        _ => self.skip_playback && f.remove,
                    };
                    on.then(|| Fault { remove: true, ..f.clone() })
                })
                .collect();
            self.player.set_skips(faults::removals(&list, a.rate, a.frames()));
        }
        if let Some(au) = self.audition {
            match self.faults.get(au.fault) {
                Some(f) if self.player.is_playing() => {
                    if au.fixed {
                        // The loop follows the brackets while they are dragged.
                        self.player.set_loop_range(f.start - LOOP_AROUND, f.end + LOOP_AROUND);
                    }
                }
                _ => self.audition = None,
            }
        }
    }

    /// Inserts a fault in time order and selects it; returns its index.
    fn insert_fault(&mut self, f: Fault) -> usize {
        let i = self.faults.iter().position(|g| g.start > f.start).unwrap_or(self.faults.len());
        self.faults.insert(i, f);
        // Indices after it move up by one.
        if let Some(s) = self.selected_fault.filter(|s| *s >= i) {
            self.selected_fault = Some(s + 1);
        }
        if let Some(au) = self.audition.as_mut().filter(|au| au.fault >= i) {
            au.fault += 1;
        }
        i
    }

    /// Marks `a..b` by hand (it never overlaps another fault).
    pub(super) fn add_fault(&mut self, a: f64, b: f64) {
        let dur = self.duration();
        let (mut a, mut b) = (a.min(b).max(0.0), a.max(b).min(dur));
        for g in &self.faults {
            if a >= g.start && a < g.end {
                a = g.end;
            }
            if b > g.start && b <= g.end {
                b = g.start;
            }
        }
        if b - a < MIN_LEN || self.faults.iter().any(|g| g.start >= a && g.end <= b) {
            self.status = "A fault is marked there already.".into();
            return;
        }
        let i = self.insert_fault(Fault::manual(a, b));
        self.select_fault(Some(i), false);
        self.record(format!("Fault marked at {}", fmt_ms(a)));
    }

    pub(super) fn delete_fault(&mut self, i: usize) {
        if i >= self.faults.len() {
            return;
        }
        self.faults.remove(i);
        self.selected_fault = match self.selected_fault {
            Some(s) if s == i => None,
            Some(s) if s > i => Some(s - 1),
            s => s,
        };
        if let Some(au) = self.audition {
            if au.fault == i {
                self.player.stop();
                self.audition = None;
            } else if au.fault > i {
                self.audition = Some(Audition { fault: au.fault - 1, ..au });
            }
        }
        self.record(format!("Fault {:02} deleted", i + 1));
    }

    /// Moves a bracket of fault `i`; it stays between its neighbours and at least
    /// 5 ms long. Records nothing (the caller does, once per drag or typed time).
    pub(super) fn set_fault_edge(&mut self, i: usize, end: bool, t: f64) {
        let dur = self.duration();
        let prev_end = if i == 0 { 0.0 } else { self.faults[i - 1].end };
        let next_start = self.faults.get(i + 1).map_or(dur, |g| g.start);
        let f = &mut self.faults[i];
        if end {
            f.end = t.clamp(f.start + MIN_LEN, next_start);
        } else {
            f.start = t.clamp(prev_end, f.end - MIN_LEN);
        }
    }

    /// Selects a fault; with `focus` the waveform shows it with a little around it,
    /// the playhead waits 5 s before it and the inspector opens its group.
    pub(super) fn select_fault(&mut self, i: Option<usize>, focus: bool) {
        self.selected_fault = i.filter(|i| *i < self.faults.len());
        let Some(i) = self.selected_fault else { return };
        self.open_faults = true;
        self.show_inspector = true;
        if focus {
            let f = self.faults[i].clone();
            self.scroll_to_faults = true;
            if !self.player.is_playing() {
                self.player.seek((f.start - LEAD_IN).max(0.0));
            }
            // Enough around it to see it: a thump is only a few hundredths of a second.
            let pad = match f.kind {
                Kind::Thump { .. } => 0.5,
                _ => 7.0f64.max(f.len() * 0.5),
            };
            self.show_range(f.start - pad, f.end + pad);
        }
    }

    /// Shows fault `i` large in the waveform, the way it is checked: a thump with a few
    /// tenths of a second around it, a skip with one turn before and after it, so the
    /// repeating shape is visible.
    pub(super) fn close_up(&mut self, i: usize) {
        let Some(f) = self.faults.get(i).cloned() else { return };
        self.spectro_mix = 0.0;
        let (before, after) = match f.kind {
            Kind::Thump { .. } => (0.15, 0.15),
            // The first play (one turn before the mark) belongs in the picture.
            Kind::Repeat { lag } => (lag * 1.1, lag * 0.3),
            Kind::Manual => ((f.len() * 2.0).clamp(0.1, 2.0), (f.len() * 2.0).clamp(0.1, 2.0)),
        };
        self.show_range(f.start - before, f.end + after);
    }

    /// Plays from 5 s before the fault to 2 s after it, with the fault as it is.
    pub(super) fn listen_before(&mut self, i: usize) {
        let Some(f) = self.faults.get(i).cloned() else { return };
        self.player.play_range((f.start - LEAD_IN).max(0.0), Some(f.end + 2.0));
        self.audition = Some(Audition { fault: i, fixed: false });
    }

    /// Loops from 4 s before to 4 s after the fault with the fault left out; a second
    /// call stops the loop. The brackets can be dragged while it plays.
    pub(super) fn toggle_loop(&mut self, i: usize) {
        if self.audition == Some(Audition { fault: i, fixed: true }) && self.player.is_playing() {
            self.player.stop();
            self.audition = None;
            return;
        }
        let Some(f) = self.faults.get(i).cloned() else { return };
        self.audition = Some(Audition { fault: i, fixed: true });
        self.player.play_loop((f.start - LOOP_AROUND).max(0.0), f.end + LOOP_AROUND);
    }

    fn looping(&self, i: usize) -> bool {
        self.audition == Some(Audition { fault: i, fixed: true }) && self.player.is_playing()
    }

    // ------------------------------------------------------------------ the list file

    /// Reads "<name>-faults.txt" beside a side that was just opened.
    pub(super) fn load_faults_beside(&mut self) {
        self.faults.clear();
        self.selected_fault = None;
        self.audition = None;
        self.faults_msg = None;
        self.faults_saved.clear();
        let Some(p) = self.audio.as_ref().and_then(|a| a.path.as_deref()).map(faults::list_path) else { return };
        let Ok(text) = std::fs::read_to_string(&p) else { return };
        match faults::parse_list(&text) {
            Ok(list) => {
                let n = list.len();
                self.faults = list;
                self.faults_saved = self.faults.clone();
                self.status.push_str(&format!(" · {n} faults from {}", file_name(&p)));
                self.faults_msg = Some(Ok(format!("{n} marked parts read from {}.", file_name(&p))));
                if n > 0 {
                    self.open_faults = true;
                }
            }
            Err(e) => self.faults_msg = Some(Err(format!("{}: {e}", file_name(&p)))),
        }
    }

    fn load_faults_dialog(&mut self) {
        let mut dlg = rfd::FileDialog::new().set_title("Load a fault list").add_filter("Marker list", &["txt"]);
        if let Some(dir) = self.audio.as_ref().and_then(|a| a.path.as_deref()).and_then(|p| p.parent()) {
            dlg = dlg.set_directory(dir);
        }
        let Some(p) = dlg.pick_file() else { return };
        match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| faults::parse_list(&t)) {
            Ok(list) => {
                let n = list.len();
                self.faults = list;
                self.selected_fault = None;
                self.audition = None;
                self.faults_saved = self.faults.clone();
                self.faults_msg = Some(Ok(format!("{n} marked parts read from {}.", file_name(&p))));
                self.record(format!("Fault list {} loaded", file_name(&p)));
            }
            Err(e) => self.faults_msg = Some(Err(format!("{}: {e}", file_name(&p)))),
        }
    }

    fn save_faults(&mut self) {
        let Some(p) = self.audio.as_ref().and_then(|a| a.path.as_deref()).map(faults::list_path) else { return };
        // A list this window did not read or write is only replaced after asking.
        if p.exists() && self.faults_saved.is_empty() && !Self::confirm_overwrite(&[file_name(&p)]) {
            return;
        }
        let r = std::fs::write(&p, faults::list_text(&self.faults)).map_err(|e| format!("{}: {e}", file_name(&p)));
        self.faults_msg = Some(match r {
            Ok(()) => {
                self.faults_saved = self.faults.clone();
                Ok(format!("Saved: {} ({} marked parts). iZotope RX can import it as regions too.", file_name(&p), self.faults.len()))
            }
            Err(e) => Err(e),
        });
    }

    // ------------------------------------------------------------------ inspector

    pub(super) fn faults_summary(&self) -> Option<RichText> {
        if self.fault_job.is_some() {
            return Some(RichText::new("searching …"));
        }
        let n = self.faults.len();
        if self.audio.is_none() {
            return None;
        }
        if n == 0 {
            return Some(RichText::new("none marked"));
        }
        let out = self.faults.iter().filter(|f| f.remove).count();
        Some(RichText::new(format!("{n} marked · {out} left out")).color(color::FAULT))
    }

    pub(super) fn faults_section(&mut self, ui: &mut Ui) {
        w::hint(
            ui,
            "Finds skips (a piece of groove plays again) and thumps (the needle knocked, e.g. jumping forward – only marked). Marked parts are left out while playing and in FLAC / WAV files; the audio file never changes.",
        );
        ui.add_space(space::XS);
        let has = self.audio.is_some();
        let progress = self.fault_job.as_ref().map(|j| j.lock().unwrap().0);
        if let Some(p) = progress {
            ui.add(
                egui::ProgressBar::new(p)
                    .desired_height(20.0)
                    .fill(color::ACCENT)
                    .text(RichText::new(format!("Looking for skips … {:.0} %", p * 100.0)).color(color::TEXT_STRONG)),
            );
        } else {
            let r = ui
                .add_enabled_ui(has, |ui| w::button_wide(ui, icons::DETECT, "Find skips"))
                .inner
                .on_hover_text("Compares every half second with the 4 seconds before it: a skip repeats the groove almost sample for sample, music never does. Also looks for thumps: a single hard knock in the low end, far louder than the music and over within about 25 ms. Takes a few seconds for a whole side.")
                .on_disabled_hover_text("Open a side first");
            if r.clicked() {
                self.start_find_skips();
            }
        }
        ui.horizontal_wrapped(|ui| {
            let r = ui
                .add_enabled_ui(has, |ui| w::button(ui, icons::PLUS, "Mark at playhead"))
                .inner
                .on_hover_text("Marks half a second at the playhead, to adjust with its brackets. Or hold Shift and drag across the waveform.")
                .on_disabled_hover_text("Open a side first");
            if r.clicked() {
                let t = self.player.position();
                self.add_fault(t, t + 0.5);
            }
            let r = ui
                .add_enabled_ui(has, |ui| w::button(ui, icons::FOLDER, "Load list …"))
                .inner
                .on_hover_text("Reads a fault list (or any iZotope RX marker list: its regions become faults)")
                .on_disabled_hover_text("Open a side first");
            if r.clicked() {
                self.load_faults_dialog();
            }
        });
        ui.checkbox(&mut self.skip_playback, "Leave marked parts out while playing")
            .on_hover_text("Play the side as the exported tracks will sound. Switch it off to hear the side exactly as recorded.");
        match &self.faults_msg {
            Some(Ok(m)) => {
                w::note(ui, Tone::Neutral, &m.clone());
            }
            Some(Err(e)) => {
                w::note(ui, Tone::Error, &e.clone());
            }
            None => {}
        }
        if self.faults.is_empty() {
            return;
        }

        ui.add_space(space::XS);
        w::subheading(ui, "Marked parts");
        let mut select = None;
        let mut action: Option<(usize, u8)> = None;
        for (i, f) in self.faults.iter().enumerate() {
            let selected = self.selected_fault == Some(i);
            let width = ui.available_width();
            let (row, resp) = ui.allocate_exact_size(Vec2::new(width, metric::CONTROL_H + 4.0), Sense::click());
            let p = ui.painter().clone();
            if selected {
                p.rect_filled(row, CornerRadius::same(metric::RADIUS), color::SELECTED);
                p.rect_filled(egui::Rect::from_min_size(row.min, Vec2::new(3.0, row.height())), CornerRadius::ZERO, color::FAULT);
            } else if resp.hovered() {
                p.rect_filled(row, CornerRadius::same(metric::RADIUS), color::RAISED);
            }
            let y = row.center().y;
            let strong = if selected { color::TEXT_STRONG } else { color::TEXT };
            p.text(egui::pos2(row.left() + 8.0, y), Align2::LEFT_CENTER, format!("{:02}", i + 1), theme::mono(), color::TEXT_SECONDARY);
            p.text(egui::pos2(row.left() + 34.0, y), Align2::LEFT_CENTER, fmt_ms(f.start), theme::mono(), strong);
            // Left out (scissors, fault colour) or only marked (secondary).
            let (icon, col) = if f.remove { (icons::SPLIT, color::FAULT) } else { (icons::VIEW, color::TEXT_SECONDARY) };
            p.text(egui::pos2(row.left() + 108.0, y), Align2::LEFT_CENTER, format!("{icon} {:.2} s", f.len()), theme::small(), col);
            let tip = format!(
                "{} · {} – {}\n{}\nClick: select, show in the waveform and put the playhead {LEAD_IN:.0} s before it.",
                f.describe(),
                fmt_ms(f.start),
                fmt_ms(f.end),
                if f.remove { "Left out while playing and exporting." } else { "Only marked: it is played and exported." }
            );
            if resp.on_hover_text(tip).clicked() {
                select = Some(i);
            }
            // The row only listens; removing the mark lives in the editor below.
            let buttons = egui::Rect::from_min_max(egui::pos2(row.right() - 2.0 * 30.0, row.top()), row.max);
            let mut child = ui.new_child(UiBuilder::new().id_salt(("fault_row", i)).max_rect(buttons).layout(egui::Layout::right_to_left(egui::Align::Center)));
            child.spacing_mut().item_spacing.x = 2.0;
            let looping = self.looping(i);
            let loop_icon = if looping { icons::PAUSE } else { icons::LISTEN };
            if w::row_icon_button(&mut child, loop_icon, if looping { "Stop the loop" } else { "Loop 4 s before to 4 s after, with this part left out" }).clicked() {
                action = Some((i, 1));
            }
            if w::row_icon_button(&mut child, icons::PLAY, "Play from 5 s before, as recorded").clicked() {
                action = Some((i, 0));
            }
        }
        if let Some(i) = select {
            self.select_fault(Some(i), true);
        }
        match action {
            Some((i, 0)) => {
                self.select_fault(Some(i), false);
                self.listen_before(i);
            }
            Some((i, 1)) => {
                self.select_fault(Some(i), false);
                self.toggle_loop(i);
            }
            _ => {}
        }

        if let Some(i) = self.selected_fault {
            self.fault_editor(ui, i);
        }

        ui.add_space(space::S);
        let has_file = self.audio.as_ref().is_some_and(|a| a.path.is_some());
        let r = ui
            .add_enabled_ui(has_file, |ui| w::button_wide(ui, icons::SAVE, "Save fault list"))
            .inner
            .on_hover_text("Writes <name>-faults.txt beside the side (iZotope RX marker format). It is read again when the side is opened.")
            .on_disabled_hover_text("The demo side has no file to save next to.");
        if r.clicked() {
            self.save_faults();
        }
        if has_file && self.faults != self.faults_saved {
            w::hint(ui, "Changes not saved yet.");
        }
    }

    fn fault_editor(&mut self, ui: &mut Ui, i: usize) {
        let f = self.faults[i].clone();
        ui.add_space(space::S);
        egui::Frame::new()
            .fill(color::FIELD)
            .stroke(Stroke::new(1.0, alpha(color::FAULT, 0.6)))
            .corner_radius(CornerRadius::same(metric::RADIUS))
            .inner_margin(egui::Margin::same(space::S as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(icons::label(icons::WARNING, &format!("Fault {:02}", i + 1))).font(theme::section()).color(color::TEXT_STRONG));
                let what = match f.kind {
                    Kind::Repeat { lag } => {
                        let times = (f.len() / lag).round() as u32 + 1;
                        format!("Skip: {lag:.3} s of groove play {times} times ({:.0} % alike)", f.score * 100.0)
                    }
                    Kind::Thump { db } => format!("Thump: a knock {db:.0} dB above the music – the needle landing after a jump, or a deep scratch."),
                    Kind::Manual => "Marked by hand. Joined with an equal-power crossfade, as the two sides need not match.".into(),
                };
                w::hint(ui, &what);
                // How to check it: what to look for in the close-up and what to listen for.
                let check = match f.kind {
                    Kind::Repeat { lag } => Some(format!(
                        "Check: the close-up shows the same shape coming back every {lag:.2} s. From 5 s before plays the repeat; \
                         Loop without it must flow on without a hiccup."
                    )),
                    Kind::Thump { .. } => Some(
                        "Check: in the close-up a thump is one or two tall strokes far above the music, over in about 25 ms \
                         (a drum hit is softer and rings longer). From 5 s before: a dull knock. If the melody jumps ahead, music \
                         is missing – leave the part out; if not, keep it."
                            .to_string(),
                    ),
                    Kind::Manual => None,
                };
                if let Some(check) = check {
                    w::note(ui, Tone::Neutral, &check);
                    if w::button(ui, icons::ZOOM_IN, "Close-up in the waveform")
                        .on_hover_text("Switches to the waveform and zooms in so the fault and a little around it fill the view.")
                        .clicked()
                    {
                        self.close_up(i);
                    }
                }
                let tip = "Type m:ss.mmm or seconds. Enter applies, Esc cancels. For the exact millisecond, zoom in with the mouse wheel and drag the bracket.";
                let start = w::property(ui, "Start", Some(tip), |ui| {
                    let (_, v) = w::committed_field(ui, Id::unique(("fault_start", i)), &fmt_ms(f.start), 112.0, true, true);
                    v
                });
                let end = w::property(ui, "End", Some(tip), |ui| {
                    let (_, v) = w::committed_field(ui, Id::unique(("fault_end", i)), &fmt_ms(f.end), 112.0, true, true);
                    v
                });
                w::property(ui, "Length", None, |ui| {
                    ui.label(RichText::new(format!("{:.3} s", f.len())).font(theme::mono()).color(color::TEXT));
                });
                for (text, end) in [(start, false), (end, true)] {
                    if let Some(text) = text {
                        match super::parse_time_input(&text) {
                            Some(t) => {
                                self.set_fault_edge(i, end, t);
                                self.record(format!("Fault {:02} {} set to {}", i + 1, if end { "end" } else { "start" }, fmt_ms(t)));
                            }
                            None => self.status = format!("\"{text}\" is not a time. Use m:ss.mmm or seconds."),
                        }
                    }
                }
                // A skip joins seamlessly only when whole repeats are left out.
                if let Kind::Repeat { lag } = f.kind {
                    let n = (f.len() / lag).round().max(1.0);
                    if (f.len() - n * lag).abs() > 0.0005 {
                        w::note(ui, Tone::Warning, &format!("Not whole turns ({:.3} s each) any more: the join may jump.", lag));
                        if w::button(ui, icons::FIT, &format!("Fit to {} turns (about {:.3} s)", n, n * lag))
                            .on_hover_text("Moves the end to where the groove at the start comes round again, exact to the sample; the start stays.")
                            .clicked()
                        {
                            let fit = self.audio.as_ref().and_then(|a| faults::fit_join(a, f.start, lag, n as usize));
                            let end = fit.unwrap_or(f.start + n * lag);
                            self.set_fault_edge(i, true, end);
                            let fitted = self.faults[i].len();
                            self.faults[i].kind = Kind::Repeat { lag: fitted / n };
                            self.record(format!("Fault {:02} fitted to the repeat", i + 1));
                            if fit.is_none() {
                                self.status = "The audio at this start does not repeat clearly; the end was set by the turn time only.".into();
                            }
                        }
                    }
                }
                let mut remove = f.remove;
                if ui
                    .checkbox(&mut remove, "Leave this part out")
                    .on_hover_text("Off: the part stays marked, but is played and exported.")
                    .changed()
                {
                    self.faults[i].remove = remove;
                    self.record(format!("Fault {:02} {}", i + 1, if remove { "left out" } else { "kept" }));
                }
                let mut xf = f.xfade_ms;
                let r = w::property(ui, "Crossfade", Some(CROSSFADE_TIP), |ui| ui.add(DragValue::new(&mut xf).range(0.0..=200.0).speed(0.5).fixed_decimals(0).suffix(" ms")));
                if r.changed() {
                    self.faults[i].xfade_ms = xf.round();
                    self.history.coalesce(self.doc(), &format!("Crossfade of fault {:02}", i + 1));
                }
                ui.add_space(space::XS);
                ui.horizontal_wrapped(|ui| {
                    if w::button(ui, icons::PLAY, "From 5 s before").on_hover_text("Plays the fault as recorded, from 5 s before to 2 s after it").clicked() {
                        self.listen_before(i);
                    }
                    let looping = self.looping(i);
                    let (icon, text) = if looping { (icons::PAUSE, "Stop loop") } else { (icons::LISTEN, "Loop without it") };
                    if w::button(ui, icon, text)
                        .on_hover_text("Plays 4 s before to 4 s after again and again, with this part left out. Drag the brackets meanwhile; the loop follows.")
                        .clicked()
                    {
                        self.toggle_loop(i);
                    }
                });
                if w::button(ui, icons::CLOSE, "Remove mark")
                    .on_hover_text("Forgets this mark (Delete key). The audio is not touched: this part is played and exported again. Ctrl+Z brings the mark back.")
                    .clicked()
                {
                    self.delete_fault(i);
                }
            });
    }
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
