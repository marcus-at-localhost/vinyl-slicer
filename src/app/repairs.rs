//! Faults (skips) in the window: "Find skips", the Repair panel with the list and the
//! selected fault, listening (as recorded from 5 s before, or looped with the fault left
//! out) and reading the fault list beside the side (`save` writes it). The regions
//! themselves, the search and the file format are in `crate::faults`; the brackets in
//! the waveform are drawn and dragged in `wave`.

use std::sync::{Arc, Mutex};

use eframe::egui::{self, Id, Rect, Ui};

use super::frame::{About, Tool};
use super::{SlicerApp, fmt_ms};
use crate::faults::{self, Fault, Kind};
use crate::ui::icons;
use crate::ui::theme::metric;
use crate::ui::widgets::{self as w, Kind as ButtonKind, Scale, SliderSpec};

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
    /// The playback it was started as.
    run: u64,
}

const CROSSFADE: SliderSpec = SliderSpec {
    label: "Crossfade",
    min: 0.0,
    max: 200.0,
    step: 1.0,
    default: faults::DEFAULT_XFADE_MS as f64,
    scale: Scale::Square,
    show: |v| format!("{v:.0} ms"),
    tip: "Blends over the join; 0 ms is a hard cut",
};

/// How many faults the list shows before it scrolls, in a window with room and without.
const ROWS: (f32, f32) = (5.0, 3.0);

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
    }

    /// Takes the result of "Find skips", ends a finished audition and tells the player
    /// which parts to jump over. Called every frame.
    pub(super) fn poll_faults(&mut self) {
        let done = self.fault_job.as_ref().filter(|_| !self.results_wait()).and_then(|s| s.lock().unwrap().1.take());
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
            let counted = |n: i32, what: &str| (n > 0).then(|| format!("{n} {what}{}", if n == 1 { "" } else { "s" }));
            self.toast(match (added, before) {
                (0, 0) => "No skips or thumps found".to_string(),
                (0, _) => "Nothing new found".to_string(),
                _ => format!("Found {}", [counted(skips, "skip"), counted(thumps, "thump")].into_iter().flatten().collect::<Vec<_>>().join(", ")),
            });
            if added > 0 {
                self.record(format!("Skips and thumps found ({added})"));
                if self.selected_fault.is_none() {
                    self.select_fault(Some(0), true);
                }
            }
        }

        if let Some(au) = self.audition {
            match self.faults.get(au.fault) {
                Some(f) if self.player.is_playing() && au.run == self.player.run() => {
                    if au.fixed {
                        // The loop follows the brackets while they are dragged.
                        self.player.set_loop_range(f.start - LOOP_AROUND, f.end + LOOP_AROUND);
                    }
                }
                _ => self.audition = None,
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
                        _ => !self.bypass && f.remove,
                    };
                    on.then(|| Fault { remove: true, ..f.clone() })
                })
                .collect();
            self.player.set_skips(faults::removals(&list, a.rate, a.frames()));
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
            self.toast("Already marked here");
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
    /// 5 ms long. Where there is no room for that it does not move. Records nothing (the
    /// caller does, once per drag or typed time).
    pub(super) fn set_fault_edge(&mut self, i: usize, end: bool, t: f64) {
        let dur = self.duration();
        let prev_end = if i == 0 { 0.0 } else { self.faults[i - 1].end };
        let next_start = self.faults.get(i + 1).map_or(dur, |g| g.start);
        let f = &mut self.faults[i];
        let (edge, min, max) = if end { (&mut f.end, f.start + MIN_LEN, next_start) } else { (&mut f.start, prev_end, f.end - MIN_LEN) };
        if min <= max && !t.is_nan() {
            *edge = t.clamp(min, max);
        }
    }

    /// Selects a fault; with `focus` the waveform shows it with a little around it,
    /// the playhead waits 5 s before it and the Repair panel opens.
    pub(super) fn select_fault(&mut self, i: Option<usize>, focus: bool) {
        self.selected_fault = i.filter(|i| *i < self.faults.len());
        let Some(i) = self.selected_fault else { return };
        self.tool = Some(Tool::Repair);
        self.scroll_fault_to = Some(i);
        if focus {
            let f = self.faults[i].clone();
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
        self.audition = Some(Audition { fault: i, fixed: false, run: self.player.run() });
    }

    /// Loops from 4 s before to 4 s after the fault with the fault left out; a second
    /// call stops the loop. The brackets can be dragged while it plays.
    pub(super) fn toggle_loop(&mut self, i: usize) {
        if self.playing(i, true) {
            self.player.stop();
            self.audition = None;
            return;
        }
        let Some(f) = self.faults.get(i).cloned() else { return };
        self.player.play_loop((f.start - LOOP_AROUND).max(0.0), f.end + LOOP_AROUND);
        self.audition = Some(Audition { fault: i, fixed: true, run: self.player.run() });
    }

    /// Whether fault `i` is being listened to, as it is or (`fixed`) without it.
    fn playing(&self, i: usize, fixed: bool) -> bool {
        let run = self.player.run();
        self.audition == Some(Audition { fault: i, fixed, run }) && self.player.is_playing()
    }

    // ------------------------------------------------------------------ the list file

    /// Reads "<name>-faults.txt" beside a side that was just opened.
    pub(super) fn load_faults_beside(&mut self) {
        self.faults.clear();
        self.selected_fault = None;
        self.audition = None;
        self.fault_problem = None;
        let Some(p) = self.audio.as_ref().and_then(|a| a.path.as_deref()).map(faults::list_path) else { return };
        if !p.exists() {
            return;
        }
        match self.read_list(&p) {
            Ok((list, missing)) => {
                self.faults = list;
                self.remember_fault_list(&p);
                self.faults_missing(missing);
            }
            Err(e) => self.list_not_loaded(&p, e),
        }
    }

    fn load_faults_dialog(&mut self) {
        let mut dlg = rfd::FileDialog::new().set_title("Load a fault list").add_filter("Marker list", &["txt"]);
        if let Some(dir) = self.audio.as_ref().and_then(|a| a.path.as_deref()).and_then(|p| p.parent()) {
            dlg = dlg.set_directory(dir);
        }
        if let Some(p) = dlg.pick_file() {
            self.load_faults_from(&p);
        }
    }

    /// Takes the marks of the list at `p` in place of the present ones.
    pub(super) fn load_faults_from(&mut self, p: &std::path::Path) {
        match self.read_list(p) {
            Ok((list, missing)) => {
                let n = list.len();
                self.faults = list;
                self.selected_fault = None;
                self.audition = None;
                // Another list's marks are not yet in the one beside the side.
                if self.side_path().is_some_and(|side| faults::list_path(&side) == p) {
                    self.remember_fault_list(p);
                    self.saved_faults_read();
                }
                self.fault_problem = None;
                self.solved(About::Faults);
                self.faults_missing(missing);
                self.toast(format!("{n} fault{} loaded", if n == 1 { "" } else { "s" }));
                self.record(format!("Fault list {} loaded", file_name(p)));
            }
            Err(e) => self.list_not_loaded(p, e),
        }
    }

    /// The faults of the list at `p` as they fit the side, and how many do not.
    fn read_list(&self, p: &std::path::Path) -> Result<(Vec<Fault>, usize), String> {
        let text = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
        Ok(faults::fit(faults::parse_list(&text)?, self.duration()))
    }

    /// Says that `n` faults of a list were not taken, if any.
    fn faults_missing(&mut self, n: usize) {
        if n > 0 {
            let what = format!("{n} fault{} not loaded", if n == 1 { "" } else { "s" });
            let fix = if n == 1 { "It is outside the recording or inside another fault." } else { "They are outside the recording or inside another fault." };
            self.report(About::Faults, what, fix);
        }
    }

    /// The marks read from the list at `p` may be written over it only if that gives the
    /// same file: what reading skips or renames would be gone.
    fn remember_fault_list(&mut self, p: &std::path::Path) {
        let same = std::fs::read_to_string(p).is_ok_and(|text| faults::list_text(&self.faults) == text);
        if same {
            self.remember_file(p);
        }
    }

    fn list_not_loaded(&mut self, p: &std::path::Path, cause: String) {
        const WHAT: &str = "Can't load the fault list";
        let fix = format!("Check {}, then load it again.", file_name(p));
        self.fault_problem = Some((WHAT.into(), fix.clone()));
        self.report(About::Faults, WHAT, fix).cause = cause;
    }

    // ------------------------------------------------------------------ panel

    /// The icons of the panel's header.
    pub(super) fn repair_icons(&mut self, ui: &mut Ui) {
        let why = self.audio.is_none().then_some("Open a recording first");
        w::icons_in_order(ui, 2, |ui| {
            w::icon_toggle(ui, &mut self.bypass, icons::POWER, "Bypass", "Bypass: for listening only, export is not affected", why);
            if w::icon_button(ui, icons::OPEN, "Load fault list…", "Load fault list… or a marker list", why).clicked() {
                self.load_faults_dialog();
            }
        });
    }

    pub(super) fn repair_panel(&mut self, ui: &mut Ui) {
        self.panel_with_action(ui, Tool::Repair, Self::fault_sections, Self::repair_action);
    }

    /// What went wrong with the list file, the list and the selected fault; false while
    /// there is nothing to show.
    fn fault_sections(&mut self, ui: &mut Ui) -> bool {
        let problem = self.fault_problem.clone();
        if let Some((what, fix)) = &problem {
            w::section(ui, true, None, |ui| w::problem(ui, what, fix));
        }
        if self.faults.is_empty() {
            return problem.is_some();
        }
        w::section(ui, problem.is_none(), None, |ui| self.fault_list(ui));
        if let Some(i) = self.selected_fault.filter(|i| *i < self.faults.len()) {
            w::section(ui, false, None, |ui| {
                ui.push_id(("fault", i), |ui| self.fault_editor(ui, i));
                if w::button(ui, ButtonKind::Secondary, "Remove mark", "Remove mark (Delete); the audio stays", None).clicked() {
                    self.delete_fault(i);
                }
            });
        }
        true
    }

    fn fault_list(&mut self, ui: &mut Ui) {
        let room = ui.ctx().content_rect().height() >= metric::SHORT_WINDOW;
        let height = if room { ROWS.0 } else { ROWS.1 } * metric::ROW_H;
        let scroll_to = self.scroll_fault_to.take();
        let mut select = None;
        egui::ScrollArea::vertical().id_salt("faults").max_height(height).min_scrolled_height(height).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, f) in self.faults.iter().enumerate() {
                let selected = self.selected_fault == Some(i);
                let kind = match f.kind {
                    Kind::Repeat { .. } => "Skip",
                    Kind::Thump { .. } => "Thump",
                    Kind::Manual => "Fault",
                };
                let number = format!("{:02}", i + 1);
                let (start, length) = (fmt_ms(f.start), format!("{:.2} s", f.len()));
                let state = if f.remove { "left out" } else { "only marked" };
                let name = format!("{number} {kind} {start}, {length}, {state}");
                let width = ui.available_width();
                let (row, r) = w::table_row(ui, width, &name, selected);
                let cell = |from: f32, to: f32| Rect::from_x_y_ranges(row.left() + from..=row.left() + to, row.y_range());
                w::cell_text(ui, cell(4.0, 30.0), &number, true, selected, false);
                w::cell_text(ui, cell(30.0, 82.0), kind, false, selected, false);
                w::cell_text(ui, cell(84.0, 156.0), &start, false, selected, false);
                if f.remove {
                    w::cell_text(ui, cell(156.0, 178.0), icons::SPLIT, false, selected, false);
                }
                w::cell_text(ui, cell(178.0, width - 2.0), &length, true, selected, true);
                if scroll_to == Some(i) {
                    r.scroll_to_me(None);
                }
                let tip = format!("{start} – {}, {state}", fmt_ms(f.end));
                if w::pointer_tip(r, &tip).clicked() {
                    select = Some(i);
                }
            }
        });
        if let Some(i) = select {
            self.select_fault(Some(i), true);
        }
    }

    fn fault_editor(&mut self, ui: &mut Ui, i: usize) {
        let f = self.faults[i].clone();
        let start = w::field_row(ui, Id::unique(("fault_start", i)), "Start", &fmt_ms(f.start));
        let end = w::field_row(ui, Id::unique(("fault_end", i)), "End", &fmt_ms(f.end));
        for (text, end) in [(start, false), (end, true)] {
            if let Some(text) = text {
                match super::parse_time_input(&text) {
                    Some(t) => {
                        self.solved_time();
                        self.set_fault_edge(i, end, t);
                        self.record(format!("Fault {:02} {} set to {}", i + 1, if end { "end" } else { "start" }, fmt_ms(t)));
                    }
                    None => self.bad_time(&text),
                }
            }
        }
        match f.kind {
            Kind::Repeat { lag } => {
                let times = (f.len() / lag).round() as u32 + 1;
                w::value_row(ui, "Plays", &format!("{times} times"), "How often this groove plays");
                if f.score > 0.0 {
                    w::value_row(ui, "Match", &format!("{:.0} %", f.score * 100.0), "How alike the plays are");
                }
                self.off_turn(ui, i, lag);
            }
            Kind::Thump { db } => w::value_row(ui, "Above music", &format!("{db:.0} dB"), "How far the knock stands out"),
            Kind::Manual => {}
        }
        ui.horizontal(|ui| {
            if w::tile(ui, icons::PLAY, "Recorded", "Play as recorded, from 5 s before", self.playing(i, false)).clicked() {
                self.listen_before(i);
            }
            if w::tile(ui, icons::REPEAT, "Repaired", "Loop 4 s before to 4 s after, without it", self.playing(i, true)).clicked() {
                self.toggle_loop(i);
            }
            if w::tile(ui, icons::FRAME, "Close-up", "Zoom the waveform in on it", false).clicked() {
                self.close_up(i);
            }
        });
        let mut remove = f.remove;
        if w::checkbox(ui, &mut remove, "Leave out", "Off: stays marked, but is played and exported", None).changed() {
            self.faults[i].remove = remove;
            self.record(format!("Fault {:02} {}", i + 1, if remove { "left out" } else { "kept" }));
        }
        let mut xfade = f64::from(self.faults[i].xfade_ms);
        let slid = w::slider(ui, &CROSSFADE, &mut xfade, None);
        if slid.began {
            self.history.seal();
        }
        if slid.changed {
            self.faults[i].xfade_ms = xfade as f32;
            let doc = self.doc();
            self.history.coalesce(doc, &format!("Crossfade of fault {:02}", i + 1));
        }
        if slid.finished {
            self.history.seal();
        }
    }

    /// A skip joins seamlessly only when whole turns are left out.
    fn off_turn(&mut self, ui: &mut Ui, i: usize, lag: f64) {
        let f = &self.faults[i];
        let (start, n) = (f.start, (f.len() / lag).round().max(1.0));
        if (f.len() - n * lag).abs() <= 0.0005 {
            return;
        }
        w::problem(ui, &format!("Not whole turns of {lag:.3} s"), "The join may jump.");
        let text = format!("Fit to {n} turn{}", if n == 1.0 { "" } else { "s" });
        if w::button(ui, ButtonKind::Secondary, &text, "Move the end to where the groove comes round", None).clicked() {
            let fit = self.audio.as_ref().and_then(|a| faults::fit_join(a, start, lag, n as usize));
            self.set_fault_edge(i, true, fit.unwrap_or(start + n * lag));
            let fitted = self.faults[i].len();
            self.faults[i].kind = Kind::Repeat { lag: fitted / n };
            self.record(format!("Fault {:02} fitted to the repeat", i + 1));
            if fit.is_none() {
                let about = About::Repeat { start: self.faults[i].start, end: self.faults[i].end };
                self.report(about, "No clear repeat here", "Listen to the join: the end follows the turn time only.");
            }
        }
    }

    fn repair_action(&mut self, ui: &mut Ui) {
        let why = self.audio.is_none().then_some("Open a recording first");
        let tip = "Mark half a second here, or Shift+drag the waveform";
        if w::button_wide(ui, ButtonKind::Secondary, "Mark at playhead", tip, why).clicked() {
            let t = self.player.position();
            self.add_fault(t, t + 0.5);
        }
        if let Some(share) = self.fault_job.as_ref().map(|j| j.lock().unwrap().0) {
            if w::progress(ui, Some(share), "Looking for skips") {
                // The search runs to its end unseen; its result is dropped.
                self.fault_job = None;
            }
        } else if w::button_wide(ui, ButtonKind::Primary, "Find skips", "Look for skips and thumps; takes a few seconds", why).clicked() {
            self.start_find_skips();
        }
    }
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
