//! The waveform workspace: overview, time ruler, boundary flags and the waveform /
//! spectrogram lane with the selection, the faults and Split's level curve. Track starts
//! are pennants pointing right, ends pennants pointing left: they differ by direction.
//! Lines over the picture have a dark outline and texts a dark backing, so both stay
//! readable on every color of the spectrum.

use std::sync::{Arc, Weak};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Galley, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2,
};

use super::frame::Tool;
use super::{Drag, Handle, PEAK_BLOCK, SPEC_HOP_S, SlicerApp, Spectro, fmt_ms, fmt_time, fmt_time_short};
use crate::detect::HOP_S;
use crate::ui::theme::{self, alpha, color, metric};
use crate::ui::widgets::{pointer_tip, ring};

/// The stop of Tab on the waveform, which takes the keys that seek.
pub(super) fn wave_id() -> Id {
    Id::unique("waveform")
}

const OVERVIEW_H: f32 = 34.0;
/// In a window under `metric::TINY_WINDOW` high.
const OVERVIEW_H_TINY: f32 = 24.0;
const RULER_H: f32 = 18.0;
const FLAG_STRIP_H: f32 = 22.0;
/// The least grab width of a flag; a wider one is grabbed over all of it.
const FLAG_W: f32 = 62.0;
/// Grab distance around a boundary line.
const LINE_GRAB: f32 = 6.0;
/// Grab distance around a fault bracket (inside the lane).
const BRACKET_GRAB: f32 = 7.0;
/// Tint of the selected track and of the selected fault.
const TRACK_TINT: f32 = 0.2;
const FAULT_TINT: f32 = 0.28;
/// How much of the picture outside all tracks is covered.
const OUTSIDE_DIM: f32 = 0.6;
/// Width of a selection frame.
const FRAME_W: f32 = 2.0;
/// Distance of the hatching lines.
const HATCH_STEP: f32 = 14.0;
/// Room around a text on its backing.
const TAG_PAD: Vec2 = Vec2::new(5.0, 2.0);
/// Width of a flag beside its text, and of its point.
const PENNANT_PAD: f32 = 8.0;
const PENNANT_TIP: f32 = 5.0;

/// A boundary flag as it is painted, and where the pointer takes it.
struct Flag {
    handle: Handle,
    /// The pennant with its point, over the height of the flag strip.
    rect: Rect,
    /// The track number, with the time where it has one; a flag can be bare.
    text: Option<Arc<Galley>>,
}

impl SlicerApp {
    /// The flags in view, the one on top last: what is painted and what is grabbed.
    /// `hot` is the hovered or dragged flag.
    fn flag_layout(&self, painter: &Painter, strip: Rect, hot: Option<Handle>) -> Vec<Flag> {
        let x_of = |t: f64| strip.left() + ((t - self.view_start) / self.view_len) as f32 * strip.width();
        let text = |s: String| painter.layout_no_wrap(s, theme::small(), color::CANVAS);
        let width = |g: &Option<Arc<Galley>>| g.as_ref().map_or(0.0, |g| g.size().x) + PENNANT_PAD + PENNANT_TIP;
        let mut flags = Vec::new();
        for (i, (s, e)) in self.slices().into_iter().enumerate() {
            let room = x_of(e) - x_of(s);
            let selected = self.selected == Some(i);
            let number = Some(text(format!("{:02}", i + 1)));
            let timed = |t: f64| Some(text(format!("{:02}  {}", i + 1, fmt_time(t))));
            // A track too narrow for both numbers gives up the end's first, then the start's.
            let start_numbered = room >= width(&number) + width(&None);
            let end_numbered = room >= 2.0 * width(&number);
            // The selected track shows its times only when both fit inside it.
            let both_timed = selected && room >= width(&timed(s)) + width(&timed(e));
            for (handle, t, numbered) in [(Handle::Start(i), s, start_numbered), (Handle::End(i), e, end_numbered)] {
                let x = x_of(t);
                if !(strip.left() - 0.5..=strip.right() + 0.5).contains(&x) {
                    continue;
                }
                let start = matches!(handle, Handle::Start(_));
                let space = if start { strip.right() - x } else { x - strip.left() };
                let long = if hot == Some(handle) || both_timed { timed(t) } else { None };
                let shown = match long {
                    // A time that would be cut off at the edge is left out.
                    Some(g) if g.size().x + PENNANT_PAD + PENNANT_TIP <= space => Some(g),
                    _ if numbered || selected || hot == Some(handle) => number.clone(),
                    _ => None,
                };
                let w = width(&shown);
                let left = if start { x } else { x - w };
                let rect = Rect::from_min_size(Pos2::new(left, strip.top()), Vec2::new(w, strip.height()));
                flags.push(Flag { handle, rect, text: shown });
            }
        }
        flags.sort_by_key(|f| {
            let (Handle::Start(i) | Handle::End(i)) = f.handle;
            (self.selected == Some(i)) as u8 * 2 + (hot == Some(f.handle)) as u8
        });
        flags
    }

    /// Ends the drag held, if any: what it moved becomes one step.
    pub(super) fn end_drag(&mut self) {
        match self.drag.take() {
            Some(Drag::Handle(Handle::Start(i))) => self.record_drag(format!("Start flag of track {:02} moved", i + 1)),
            Some(Drag::Handle(Handle::End(i))) => self.record_drag(format!("End flag of track {:02} moved", i + 1)),
            Some(Drag::Bracket { i, end }) => self.record_drag(format!("Fault {:02} {} moved", i + 1, if end { "end" } else { "start" })),
            Some(Drag::NewFault { anchor, to }) if (to - anchor).abs() >= 0.005 => self.add_fault(anchor, to),
            _ => {}
        }
    }

    /// The flag being dragged, else the one the pointer was on in the last frame.
    fn hot_flag(&self) -> Option<Handle> {
        match self.drag {
            Some(Drag::Handle(h)) => Some(h),
            _ => self.hovered_flag,
        }
    }

    /// Where a click on the free waveform, or a key, takes the playhead: its track is
    /// selected, and a running playback goes on from there.
    pub(super) fn seek_to(&mut self, t: f64) {
        let t = t.clamp(0.0, self.duration());
        self.selected_fault = None;
        let track = self.track_at(t);
        self.select_track(track, false);
        if self.player.is_playing() {
            self.player.play_range(t, None);
        } else {
            self.player.seek(t);
        }
    }

    /// `seek_to` from the keyboard: the view follows the playhead out of it.
    pub(super) fn seek_by(&mut self, step: f64) {
        self.seek_to(self.player.position() + step);
        let (at, margin) = (self.player.position(), self.view_len * 0.1);
        if at < self.view_start {
            self.view_start = at - margin;
        } else if at > self.view_start + self.view_len {
            self.view_start = at - self.view_len + margin;
        }
        self.clamp_view();
    }

    /// The waveform's place in the order of Tab, before the table. It is drawn before the
    /// waveform, so it takes the place that had in the frame before.
    pub(super) fn wave_stop(&mut self, ui: &mut Ui) {
        let resp = ui.interact(self.wave_rect, wave_id(), Sense::FOCUSABLE);
        let slices = self.slices();
        let track = self.selected.filter(|i| *i < slices.len());
        let track = track.map_or("no track selected".into(), |i| format!("track {} of {} selected", i + 1, slices.len()));
        let (at, end) = (self.player.position(), self.duration());
        let value = format!("Playhead {}, {track}", fmt_time(at));
        resp.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(egui::Role::Slider, true, "Waveform");
            info.current_text_value = Some(value.clone());
            info
        });
        ui.ctx().accesskit_node_builder(resp.id, |node| {
            // A screen reader steps a slider: here as Left and Right do.
            node.add_action(egui::accesskit::Action::Increment);
            node.add_action(egui::accesskit::Action::Decrement);
            node.set_numeric_value(at);
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(end);
        });
        if resp.has_focus() {
            // The arrows belong to the waveform and do not move the focus.
            let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
        }
        let steps = ui.input(|i| {
            use egui::accesskit::Action;
            i.num_accesskit_action_requests(resp.id, Action::Increment) as f64
                - i.num_accesskit_action_requests(resp.id, Action::Decrement) as f64
        });
        if steps != 0.0 && self.dialog.is_none() {
            self.seek_by(steps * super::SEEK_S);
        }
    }

    pub(super) fn wave_area(&mut self, ui: &mut Ui) {
        let full = ui.available_rect_before_wrap();
        ui.allocate_rect(full, Sense::hover());
        let painter = ui.painter_at(full);
        painter.rect_filled(full, CornerRadius::ZERO, color::CANVAS);

        // A very low window leaves the wave its height: less room around the rest.
        let tiny = ui.ctx().content_rect().height() < metric::TINY_WINDOW;
        let (margin, overview_h, gap) = if tiny { (2.0, OVERVIEW_H_TINY, 2.0) } else { (10.0, OVERVIEW_H, 8.0) };
        let inner = full.shrink2(Vec2::new(12.0, margin));
        let overview = Rect::from_min_size(inner.min, Vec2::new(inner.width(), overview_h));
        let ruler = Rect::from_min_size(Pos2::new(inner.left(), overview.bottom() + gap), Vec2::new(inner.width(), RULER_H));
        let flags = Rect::from_min_size(Pos2::new(inner.left(), ruler.bottom()), Vec2::new(inner.width(), FLAG_STRIP_H));
        let lane = Rect::from_min_max(Pos2::new(inner.left(), flags.bottom()), inner.max);

        let dur = self.duration();
        self.overview_ui(ui, overview, dur);
        self.clamp_view();
        let (t0, t1) = (self.view_start, self.view_start + self.view_len);
        let x_of = |t: f64| lane.left() + ((t - t0) / (t1 - t0)) as f32 * lane.width();
        let t_of = |x: f32| t0 + ((x - lane.left()) / lane.width()) as f64 * (t1 - t0);

        let px_per_s = lane.width() as f64 / (t1 - t0);
        let slices = self.slices();

        // Interaction over flags and lane.
        let area = Rect::from_min_max(flags.min, lane.max);
        // The focus is on the stop of `wave_stop`, which the pointer never reaches.
        let resp = ui.interact(area, ui.scope_id().with("wave"), Sense::CLICK | Sense::DRAG);
        // A click or drag here shows no focus ring.
        if resp.is_pointer_button_down_on() {
            ui.memory_mut(|m| m.surrender_focus(wave_id()));
        }
        self.wave_rect = area;
        let handles: Vec<(Handle, f64)> = slices.iter().enumerate().flat_map(|(i, r)| [(Handle::Start(i), r.0), (Handle::End(i), r.1)]).collect();
        // Start flags hang right of their line, end flags left, so close markers can
        // each be grabbed by their own flag.
        let layout = self.flag_layout(&painter, flags, self.hot_flag());
        // The flag seen under the pointer, else one whose grab area reaches it; of two,
        // the one on top.
        let flag_at = |p: Pos2| -> Option<Handle> {
            let grab = |f: &Flag| {
                let more = (FLAG_W - f.rect.width()).max(0.0);
                let mut r = f.rect;
                match f.handle {
                    Handle::Start(_) => r.max.x += more,
                    Handle::End(_) => r.min.x -= more,
                }
                r.expand(2.0)
            };
            let seen = layout.iter().rev().find(|f| f.rect.contains(p));
            seen.or_else(|| layout.iter().rev().find(|f| grab(f).contains(p))).map(|f| f.handle)
        };
        let near = |p: Pos2| -> Option<Handle> {
            flag_at(p).or_else(|| {
                handles
                    .iter()
                    .map(|(h, t)| (*h, (x_of(*t) - p.x).abs()))
                    .filter(|(_, d)| *d <= LINE_GRAB)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(h, _)| h)
            })
        };
        let fault_x: Vec<(f64, f64)> = self.faults.iter().map(|f| (f.start, f.end)).collect();
        // A fault bracket is grabbed inside the lane; the nearest one wins.
        let near_bracket = |p: Pos2| -> Option<(usize, bool)> {
            if !lane.contains(p) {
                return None;
            }
            let mut best: Option<(usize, bool, f32)> = None;
            for (i, (s, e)) in fault_x.iter().enumerate() {
                for (t, end) in [(*s, false), (*e, true)] {
                    let d = (x_of(t) - p.x).abs();
                    if d <= BRACKET_GRAB && best.is_none_or(|b| d < b.2) {
                        best = Some((i, end, d));
                    }
                }
            }
            best.map(|b| (b.0, b.1))
        };
        let fault_at = |p: Pos2| -> Option<usize> {
            if !lane.contains(p) {
                return None;
            }
            let t = t_of(p.x);
            fault_x.iter().position(|(s, e)| t >= *s && t <= *e)
        };
        let shift = ui.input(|i| i.modifiers.shift);
        let hover_bracket = resp.hover_pos().and_then(near_bracket);
        let hover = if hover_bracket.is_some() { None } else { resp.hover_pos().and_then(near) };
        if let Some(h) = hover {
            let by_hand = |yes: bool| if yes { ", set by hand" } else { "" };
            let tip = match h {
                Handle::Start(0) => "Start of track 01: drag to move".to_string(),
                Handle::Start(i) if self.cuts.get(i - 1).is_some_and(|c| c.manual) => {
                    format!("Track {:02} start, set by hand: drag, right-click joins", i + 1)
                }
                Handle::Start(i) => format!("Start of track {:02}: drag to move, right-click to join", i + 1),
                Handle::End(i) => {
                    format!("End of track {:02}{}: drag to move", i + 1, by_hand(self.end_overrides.contains_key(&i)))
                }
            };
            pointer_tip(resp.clone(), &tip);
        }
        if let Some((i, end)) = hover_bracket {
            let tip = format!("{} of fault {:02}: drag to adjust, wheel to zoom", if end { "End" } else { "Start" }, i + 1);
            pointer_tip(resp.clone(), &tip);
        } else if let Some(i) = hover.is_none().then(|| resp.hover_pos().and_then(fault_at)).flatten() {
            pointer_tip(resp.clone(), &format!("Fault {:02}: click to select and repair", i + 1));
        }
        if hover.is_some() || hover_bracket.is_some() || matches!(self.drag, Some(Drag::Handle(_) | Drag::Bracket { .. })) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        } else if shift && resp.hover_pos().is_some_and(|p| lane.contains(p)) || matches!(self.drag, Some(Drag::NewFault { .. })) {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        if resp.drag_started() {
            // What is dragged, and from where, is where the button went down: the pointer
            // has moved on by the time this is known to be a drag.
            let press = ui.input(|i| i.pointer.press_origin());
            if let Some(p) = press.or_else(|| resp.interact_pointer_pos()) {
                let drag = match (near_bracket(p), near(p)) {
                    (Some((i, end)), _) => Drag::Bracket { i, end },
                    (None, Some(h)) => Drag::Handle(h),
                    (None, None) if shift && lane.contains(p) => {
                        let t = t_of(p.x).clamp(0.0, dur);
                        Drag::NewFault { anchor: t, to: t }
                    }
                    (None, None) => Drag::Pan { view_start: self.view_start, x: p.x },
                };
                let held = match drag {
                    Drag::Handle(h) => handles.iter().find(|(o, _)| *o == h).map(|(_, t)| *t),
                    Drag::Bracket { i, end } => fault_x.get(i).map(|(s, e)| if end { *e } else { *s }),
                    _ => None,
                };
                self.drag_from = (held.unwrap_or_default(), t_of(p.x));
                self.drag = Some(drag);
            }
        }
        if resp.dragged() {
            if let (Some(p), Some(d)) = (resp.interact_pointer_pos(), self.drag) {
                let t = t_of(p.x).clamp(0.0, dur);
                // A cut or bracket keeps its distance to the pointer: it moves as far.
                let (held, pressed) = self.drag_from;
                let moved = (held + (t_of(p.x) - pressed)).clamp(0.0, dur);
                match d {
                    Drag::Pan { view_start, x } => {
                        self.view_start = view_start - ((p.x - x) / lane.width()) as f64 * self.view_len;
                        self.clamp_view();
                    }
                    Drag::Bracket { i, end } => {
                        if i < self.faults.len() {
                            self.set_fault_edge(i, end, moved);
                            self.selected_fault = Some(i);
                        }
                    }
                    Drag::NewFault { anchor, .. } => self.drag = Some(Drag::NewFault { anchor, to: t }),
                    Drag::Handle(Handle::Start(i)) => {
                        // A start may go into the track before, whose end gives way.
                        let slices = self.slices();
                        let t = Self::limit_start(&slices, i, moved);
                        // Only a real move counts as an edit; the step is recorded when
                        // the drag ends (one Undo per drag).
                        if slices.get(i).map(|r| r.0) != Some(t) {
                            self.set_start(i, Some(t));
                            self.edited = true;
                        }
                        self.select_track(Some(i), false);
                    }
                    Drag::Handle(Handle::End(i)) => {
                        let slices = self.slices();
                        let my_start = slices.get(i).map(|r| r.0).unwrap_or(self.side_start);
                        let next_start = slices.get(i + 1).map(|r| r.0).unwrap_or(dur);
                        let t = moved.min(next_start).max(my_start + 0.2);
                        if slices.get(i).map(|r| r.1) != Some(t) {
                            self.set_end(i, Some(t));
                            self.edited = true;
                        }
                        self.select_track(Some(i), false);
                    }
                }
            }
        }
        if resp.drag_stopped() {
            self.end_drag();
        }
        if resp.double_clicked() {
            // Not on a flag: there it would split the track beside its own cut.
            if let Some(p) = resp.interact_pointer_pos().filter(|p| flag_at(*p).is_none()) {
                self.add_cut(t_of(p.x));
                if let Some(i) = self.selected {
                    self.scroll_table_to = Some(i);
                }
            }
        } else if resp.clicked() {
            let p = resp.interact_pointer_pos();
            let on_fault = p.and_then(|p| near_bracket(p).map(|b| (b.0, false)).or_else(|| fault_at(p).map(|i| (i, true))));
            if let Some((i, body)) = on_fault {
                // A click on a fault selects it; on its body the playhead waits 5 s before it.
                self.select_fault(Some(i), false);
                if body && !self.player.is_playing() {
                    self.player.seek((self.faults[i].start - super::repairs::LEAD_IN).max(0.0));
                }
            } else if let Some(p) = p {
                self.selected_fault = None;
                match near(p) {
                    Some(Handle::Start(i)) | Some(Handle::End(i)) => {
                        self.select_track(Some(i), false);
                        let slices = self.slices();
                        self.player.seek(slices[i.min(slices.len() - 1)].0);
                    }
                    None => self.seek_to(t_of(p.x)),
                }
            }
        }
        if resp.secondary_clicked() {
            // Right-click on a track start joins the track with the one before it.
            if let Some(Handle::Start(i)) = resp.interact_pointer_pos().and_then(near) {
                self.join_with_previous(i);
            }
        }
        if resp.hovered() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
            if let Some(p) = resp.hover_pos() {
                if scroll.y != 0.0 {
                    self.zoom_at(t_of(p.x), (-(scroll.y as f64) * 0.003).exp());
                }
                if zoom != 1.0 {
                    self.zoom_at(t_of(p.x), 1.0 / zoom as f64);
                }
            }
            if scroll.x != 0.0 {
                self.view_start -= scroll.x as f64 / px_per_s;
                self.clamp_view();
            }
        }

        // Kept while the button is down, so that a drag takes the flag as it was pressed.
        if !resp.is_pointer_button_down_on() {
            self.hovered_flag = hover;
        }
        self.draw_timeline(ui, &painter, ruler, flags, lane, hover, hover_bracket);
        // Time under the pointer.
        if let Some(p) = resp.hover_pos().filter(|p| lane.contains(*p)) {
            let t = self.view_start + ((p.x - lane.left()) / lane.width()) as f64 * self.view_len;
            let at = Pos2::new(p.x + 8.0, lane.top() + 6.0);
            Tag::new(&painter, at, Align2::LEFT_TOP, fmt_time(t), color::TEXT, color::CANVAS).paint(&painter);
        }
        if ui.memory(|m| m.has_focus(wave_id())) {
            ring(ui, area);
        }
    }

    /// The level curve, threshold and groove noise belong to Split, which alone uses them.
    pub(super) fn show_level(&self) -> bool {
        self.tool == Some(Tool::Split) && self.level_on
    }

    /// Ruler, picture and everything on it, in the view as it is after the input.
    #[allow(clippy::too_many_arguments)]
    fn draw_timeline(
        &self, ui: &mut Ui, painter: &Painter, ruler: Rect, flags: Rect, lane: Rect,
        hover: Option<Handle>, hover_bracket: Option<(usize, bool)>,
    ) {
        let (t0, t1) = (self.view_start, self.view_start + self.view_len);
        let x_of = |t: f64| lane.left() + ((t - t0) / (t1 - t0)) as f32 * lane.width();
        let slices = self.slices();
        let in_view = |x: f32| (lane.left() - 0.5..=lane.right() + 0.5).contains(&x);
        // The part of the lane between two times, if any of it is in view.
        let span = |a: f64, b: f64| {
            let (xa, xb) = (x_of(a).max(lane.left()), x_of(b).min(lane.right()));
            (xb > xa).then(|| Rect::from_x_y_ranges(xa..=xb, lane.y_range()))
        };

        // Ruler and faint grid.
        let px_per_s = lane.width() as f64 / (t1 - t0);
        let step = [0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0]
            .into_iter()
            .find(|s| s * px_per_s >= 90.0)
            .unwrap_or(1200.0);
        let mut t = (t0 / step).ceil() * step;
        while t <= t1 {
            let x = x_of(t);
            painter.line_segment([Pos2::new(x, ruler.bottom() - 5.0), Pos2::new(x, ruler.bottom())], Stroke::new(1.0, color::EDGE));
            painter.text(Pos2::new(x + 4.0, ruler.center().y - 2.0), Align2::LEFT_CENTER, fmt_time_short(t, step), theme::small(), color::DIM);
            painter.line_segment([Pos2::new(x, lane.top()), Pos2::new(x, lane.bottom())], Stroke::new(1.0, alpha(color::TEXT, 0.035)));
            t += step;
        }

        // Waveform and spectrogram, blended by the slider of the footer: the left half of
        // the slider fades the spectrogram in, the right half the wave out.
        if self.spectro_mix > 0.0 {
            self.draw_spectro(ui, lane, t0, t1, (self.spectro_mix * 2.0).min(1.0));
        }
        if self.spectro_mix < 1.0 {
            self.draw_wave(painter, lane, t0, t1, 1.0 - self.spectro_mix);
        }

        // Dimmed outside all tracks; the selected track is tinted, never the others dimmed.
        let mut outside = vec![(0.0, self.side_start), (self.side_end, self.duration())];
        outside.extend(slices.windows(2).map(|w| (w[0].1, w[1].0)));
        for r in outside.into_iter().filter_map(|(a, b)| span(a, b)) {
            painter.rect_filled(r, CornerRadius::ZERO, alpha(color::CANVAS, OUTSIDE_DIM));
        }
        let selected = self.selected.and_then(|i| slices.get(i)).copied();
        if let Some(r) = selected.and_then(|(s, e)| span(s, e)) {
            painter.rect_filled(r, CornerRadius::ZERO, alpha(color::ACCENT, TRACK_TINT));
        }

        // Texts are painted last, so that no line runs through them.
        let mut tags = Vec::new();
        self.draw_fault_areas(painter, lane, &x_of, &mut tags);
        if self.show_level() {
            self.draw_level(painter, lane, t0, t1, &mut tags);
        }

        // Boundary lines, in the order of their flags: the selected track's on top.
        let flag_row = self.flag_layout(painter, flags, self.hot_flag());
        let hot = |h: Handle| hover == Some(h) || matches!(self.drag, Some(Drag::Handle(d)) if d == h);
        let selected_flag = |h: Handle| matches!(h, Handle::Start(i) | Handle::End(i) if self.selected == Some(i));
        let flag_color = |h: Handle| if selected_flag(h) { color::FOCUS } else { color::LABEL };
        for f in &flag_row {
            let x = if matches!(f.handle, Handle::Start(_)) { f.rect.left() } else { f.rect.right() };
            let width = if selected_flag(f.handle) || hot(f.handle) { 2.0 } else { 1.0 };
            let points = [Pos2::new(x, flags.top() + 3.0), Pos2::new(x, lane.bottom())];
            outlined_line(painter, points, Stroke::new(width, flag_color(f.handle)));
        }

        // The frames of the selection, over the lines that share their sides.
        let frame = |a: f64, b: f64| {
            let inside = lane.shrink(FRAME_W);
            let (xa, xb) = (x_of(a), x_of(b));
            (xb >= lane.left() && xa <= lane.right()).then(|| {
                let xa = xa.clamp(inside.left(), inside.right());
                Rect::from_x_y_ranges(xa..=xb.min(inside.right()).max(xa + 2.0 * FRAME_W), inside.y_range())
            })
        };
        if let Some(r) = selected.and_then(|(s, e)| frame(s, e)) {
            selection_frame(painter, r);
        }
        if let Some(r) = self.selected_fault.and_then(|i| self.faults.get(i)).and_then(|f| frame(f.start, f.end)) {
            selection_frame(painter, r);
        }

        for f in flag_row {
            pennant(painter, &f, flag_color(f.handle), hot(f.handle));
        }

        self.draw_brackets(painter, lane, &x_of, hover_bracket, &mut tags);

        // Playhead.
        let x = x_of(self.player.position());
        if in_view(x) {
            outlined_line(painter, [Pos2::new(x, flags.top()), Pos2::new(x, lane.bottom())], Stroke::new(1.0, color::TEXT));
            let y = ruler.bottom();
            painter.add(Shape::convex_polygon(
                vec![Pos2::new(x - 5.0, y - 7.0), Pos2::new(x + 5.0, y - 7.0), Pos2::new(x, y)],
                color::TEXT,
                Stroke::new(1.0, color::CANVAS),
            ));
        }
        for tag in tags {
            tag.paint(painter);
        }
    }

    /// What lies on the faults' parts of the lane: the tint of the selected one, hatching
    /// on a part left out and the turns of a selected skip. Brackets come later, on top.
    fn draw_fault_areas(&self, painter: &Painter, lane: Rect, x_of: &impl Fn(f64) -> f32, tags: &mut Vec<Tag>) {
        for (i, f) in self.faults.iter().enumerate() {
            let (xa, xb) = (x_of(f.start).max(lane.left()), x_of(f.end).min(lane.right()));
            if xb < lane.left() || xa > lane.right() {
                continue;
            }
            let r = Rect::from_x_y_ranges(xa..=xb.max(xa + 2.0), lane.y_range());
            let sel = self.selected_fault == Some(i);
            let p = painter.with_clip_rect(r);
            if sel {
                p.rect_filled(r, CornerRadius::ZERO, alpha(color::ACCENT, FAULT_TINT));
            }
            if f.remove {
                // Diagonal hatching: "this part is cut out". All outlines first, so that
                // no outline cuts into a neighbor line.
                let h = r.height();
                let count = ((r.width() + h) / HATCH_STEP) as usize + 1;
                for stroke in [Stroke::new(1.0 + 2.0, color::CANVAS), Stroke::new(1.0, color::TEXT)] {
                    for k in 0..count {
                        let x = r.left() - h + k as f32 * HATCH_STEP;
                        p.line_segment([Pos2::new(x, r.bottom()), Pos2::new(x + h, r.top())], stroke);
                    }
                }
            }
            // The selected skip: a dashed line at every turn, from the first play (one turn
            // before the mark) to its end, so the repeating stretches can be compared.
            if let (true, Some(lag)) = (sel, f.lag()) {
                let n = (f.len() / lag).round() as usize;
                let lp = painter.with_clip_rect(lane);
                let mut prev_x = None;
                for k in 0..=n + 1 {
                    let t = f.start + (k as f64 - 1.0) * lag;
                    let x = x_of(t);
                    if (lane.left()..=lane.right()).contains(&x) {
                        dashed(&lp, [Pos2::new(x, lane.top()), Pos2::new(x, lane.bottom())], 1.0, 5.0, 4.0);
                    }
                    if let Some(px) = prev_x.filter(|_| k <= n + 1) {
                        let label = match k {
                            1 => "1st play".to_string(),
                            2 => "2nd".to_string(),
                            3 => "3rd".to_string(),
                            k => format!("{k}th"),
                        };
                        let cx = (px + x) / 2.0;
                        if (lane.left() + 20.0..=lane.right() - 20.0).contains(&cx) && x - px > 50.0 {
                            // Below the two rows of the brackets' times.
                            let at = Pos2::new(cx, lane.top() + 50.0);
                            tags.push(Tag::new(painter, at, Align2::CENTER_TOP, label, color::TEXT, color::CANVAS));
                        }
                    }
                    prev_x = Some(x);
                }
            }
        }
    }

    /// Fault brackets: "[" at the start and "]" at the end, over the full lane height,
    /// with the fault's number at the bottom. The selected fault and the hovered or dragged
    /// bracket show their time to the millisecond. A fault being marked with Shift+drag is
    /// shown with its length.
    fn draw_brackets(&self, painter: &Painter, lane: Rect, x_of: &impl Fn(f64) -> f32, hover: Option<(usize, bool)>, tags: &mut Vec<Tag>) {
        let in_view = |x: f32| (lane.left() - 0.5..=lane.right() + 0.5).contains(&x);
        for (i, f) in self.faults.iter().enumerate() {
            let sel = self.selected_fault == Some(i);
            let (xa, xb) = (x_of(f.start).max(lane.left()), x_of(f.end).min(lane.right()));
            if xb - xa > 30.0 {
                let (text, back) = if sel { (color::CANVAS, color::FOCUS) } else { (color::TEXT, color::CANVAS) };
                let at = Pos2::new(xa + 4.0, lane.bottom() - 6.0);
                tags.push(Tag::new(painter, at, Align2::LEFT_BOTTOM, format!("{:02}", i + 1), text, back));
            }
            for (t, end) in [(f.start, false), (f.end, true)] {
                let x = x_of(t);
                if !in_view(x) {
                    continue;
                }
                let hot = hover == Some((i, end)) || matches!(self.drag, Some(Drag::Bracket { i: d, end: e }) if d == i && e == end);
                let width = if hot || sel { 2.5 } else { 1.5 };
                let dir = if end { -1.0 } else { 1.0 };
                let (top, bottom) = (lane.top() + 1.0, lane.bottom() - 1.0);
                let serif = if hot || sel { 9.0 } else { 6.0 };
                let points = vec![
                    Pos2::new(x + dir * serif, top),
                    Pos2::new(x, top),
                    Pos2::new(x, bottom),
                    Pos2::new(x + dir * serif, bottom),
                ];
                outlined_path(painter, points, Stroke::new(width, if sel { color::FOCUS } else { color::TEXT }));
                if hot || sel {
                    let mut tag = Tag::new(painter, Pos2::ZERO, Align2::LEFT_TOP, fmt_ms(t), color::TEXT, color::CANVAS);
                    let w = tag.rect.width();
                    // Inside the region; on a fault narrower than the tag, the end's time
                    // goes outside, right of its bracket, so it never covers the start's.
                    let narrow = x_of(f.end) - x_of(f.start) < w + 4.0;
                    let left = if !end || narrow { x + 2.0 } else { x - w - 2.0 };
                    // The end's time sits one row lower, so both stay readable on a short fault.
                    let y = if end { top + 26.0 } else { top + 4.0 };
                    tag.rect = tag.rect.translate(Vec2::new(left, y));
                    tags.push(tag);
                }
            }
        }
        if let Some(Drag::NewFault { anchor, to }) = self.drag {
            let (a, b) = (x_of(anchor.min(to)), x_of(anchor.max(to)));
            let r = Rect::from_x_y_ranges(a.max(lane.left())..=b.min(lane.right()).max(a + 1.0), lane.y_range());
            painter.rect_filled(r, CornerRadius::ZERO, alpha(color::ACCENT, FAULT_TINT));
            selection_frame(painter, r.shrink2(Vec2::new(0.0, FRAME_W)));
            let at = Pos2::new(r.left() + 4.0, lane.top() + 4.0);
            let length = format!("{:.3} s", (to - anchor).abs());
            tags.push(Tag::new(painter, at, Align2::LEFT_TOP, length, color::TEXT, color::CANVAS));
        }
    }

    /// The spectrogram in the lane as one image (not single cells, which would be far
    /// too many draw calls). It is kept while the side, the view and the size stay as they
    /// are: only then is there a new picture for the graphics card.
    fn draw_spectro(&self, ui: &mut Ui, rect: Rect, t0: f64, t1: f64, opacity: f32) {
        let Some(sp) = &self.spectro else { return };
        if rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }
        let cols = rect.width().max(1.0) as usize;
        let rows = rect.height().max(1.0) as usize;
        // With the window it belongs to, like the picture itself.
        let kept = ui.ctx().data(|d| d.get_temp::<SpectroPicture>(Id::unique(SPECTRO_PICTURE)));
        let picture = kept.filter(|p| std::ptr::eq(p.of.as_ptr(), Arc::as_ptr(sp)) && p.view == (t0, t1) && p.texture.resolution() == [cols, rows]);
        let picture = picture.unwrap_or_else(|| {
            let image = spectro_image(sp, (t0, t1), [cols, rows]);
            let texture = ui.ctx().load_texture("spectrogram", image, egui::TextureOptions::NEAREST);
            let picture = SpectroPicture { of: Arc::downgrade(sp), view: (t0, t1), texture };
            ui.ctx().data_mut(|d| d.insert_temp(Id::unique(SPECTRO_PICTURE), picture.clone()));
            picture
        });
        let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
        let painter = ui.painter_at(rect);
        painter.image(picture.texture.id(), rect, uv, theme::image_tint(opacity));
    }

    fn overview_ui(&mut self, ui: &mut Ui, rect: Rect, dur: f64) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(metric::RADIUS), color::CANVAS);
        let Some(peaks) = &self.peaks else { return };
        let n = peaks.data.len();
        let cols = rect.width().max(1.0) as usize;
        let mid = rect.center().y;
        let h = rect.height() / 2.0 - 3.0;
        let x_of = |t: f64| rect.left() + (t / dur) as f32 * rect.width();
        if let Some((s, e)) = self.selected.and_then(|i| self.slices().get(i).copied()) {
            painter.rect_filled(Rect::from_x_y_ranges(x_of(s)..=x_of(e), rect.y_range()), CornerRadius::ZERO, alpha(color::ACCENT, TRACK_TINT));
        }
        for px in 0..cols {
            let b0 = px * n / cols;
            let b1 = ((px + 1) * n / cols).max(b0 + 1).min(n);
            if b0 >= n {
                break;
            }
            let (mut lo, mut hi) = (0f32, 0f32);
            for p in &peaks.data[b0..b1] {
                lo = lo.min(p[0]);
                hi = hi.max(p[1]);
            }
            let x = rect.left() + px as f32 + 0.5;
            painter.line_segment([Pos2::new(x, mid - hi * h), Pos2::new(x, mid - lo * h)], Stroke::new(1.0, color::LABEL));
        }
        for f in &self.faults {
            let (a, b) = (x_of(f.start), x_of(f.end).max(x_of(f.start) + 2.0));
            painter.rect_filled(Rect::from_x_y_ranges(a..=b, rect.bottom() - 10.0..=rect.bottom() - 1.0), CornerRadius::ZERO, color::TEXT);
        }
        for (s, _) in self.slices() {
            let x = x_of(s);
            painter.line_segment([Pos2::new(x, rect.top() + 2.0), Pos2::new(x, rect.bottom() - 2.0)], Stroke::new(1.0, alpha(color::LABEL, 0.8)));
        }
        let view = Rect::from_x_y_ranges(x_of(self.view_start)..=x_of(self.view_start + self.view_len).max(x_of(self.view_start) + 3.0), rect.y_range());
        painter.rect_filled(view, CornerRadius::same(metric::RADIUS), alpha(color::TEXT, 0.06));
        painter.rect_stroke(view, CornerRadius::same(metric::RADIUS), Stroke::new(1.0, color::ACCENT), StrokeKind::Inside);
        let px = x_of(self.player.position());
        outlined_line(&painter, [Pos2::new(px, rect.top()), Pos2::new(px, rect.bottom())], Stroke::new(1.0, color::TEXT));
        let resp = ui.interact(rect, ui.scope_id().with("overview"), Sense::CLICK | Sense::DRAG);
        let resp = pointer_tip(resp, "Click or drag to move the view");
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Overview"));
        // Kept like a drag of the waveform, so that Esc can put the view back.
        if resp.drag_started() {
            self.drag = Some(Drag::Pan { view_start: self.view_start, x: 0.0 });
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
        if resp.clicked() || resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                let t = ((p.x - rect.left()) / rect.width()) as f64 * dur;
                self.view_start = t - self.view_len / 2.0;
                self.clamp_view();
            }
        }
    }

    fn draw_wave(&self, painter: &egui::Painter, rect: Rect, t0: f64, t1: f64, opacity: f32) {
        let (Some(a), Some(peaks)) = (&self.audio, &self.peaks) else { return };
        // A knock can exceed full scale; it is cut at the edge of the lane.
        let painter = &painter.with_clip_rect(rect);
        let wave_col = alpha(color::LABEL, opacity);
        let rate = a.rate as f64;
        let ch = a.channels;
        let frames = a.frames();
        let mid = rect.center().y;
        let h = rect.height() / 2.0 - 6.0;
        let cols = rect.width().max(1.0) as usize;
        painter.line_segment([Pos2::new(rect.left(), mid), Pos2::new(rect.right(), mid)], Stroke::new(1.0, color::LINE));
        let mut prev: Option<Pos2> = None;
        let per_px = (t1 - t0) * rate / cols as f64;
        for px in 0..cols {
            let fa = ((t0 + (t1 - t0) * px as f64 / cols as f64) * rate).max(0.0) as usize;
            let fb = ((t0 + (t1 - t0) * (px + 1) as f64 / cols as f64) * rate) as usize;
            if fa >= frames {
                break;
            }
            let fb = fb.clamp(fa + 1, frames);
            let x = rect.left() + px as f32 + 0.5;
            if per_px < 2.0 {
                // Very close zoom: draw the sample curve.
                let v = a.samples[fa * ch..fa * ch + ch].iter().sum::<f32>() / ch as f32;
                let p = Pos2::new(x, mid - v * h);
                if let Some(q) = prev {
                    painter.line_segment([q, p], Stroke::new(1.5, wave_col));
                }
                prev = Some(p);
                continue;
            }
            let (mut lo, mut hi) = (0f32, 0f32);
            if fb - fa >= PEAK_BLOCK * 2 {
                for p in &peaks.data[fa / PEAK_BLOCK..(fb / PEAK_BLOCK).min(peaks.data.len())] {
                    lo = lo.min(p[0]);
                    hi = hi.max(p[1]);
                }
            } else {
                for v in &a.samples[fa * ch..fb * ch] {
                    lo = lo.min(*v);
                    hi = hi.max(*v);
                }
            }
            painter.line_segment([Pos2::new(x, mid - hi * h), Pos2::new(x, mid - lo * h - 0.5)], Stroke::new(1.0, wave_col));
        }
    }

    /// The level curve (solid), the threshold (dashed) and the groove noise (dotted).
    fn draw_level(&self, painter: &Painter, rect: Rect, t0: f64, t1: f64, tags: &mut Vec<Tag>) {
        let Some(an) = &self.analysis else { return };
        let painter = &painter.with_clip_rect(rect);
        let lo = an.floor_db - 8.0;
        let hi = (an.music_db + 12.0).max(lo + 30.0);
        let y_of = |db: f32| rect.bottom() - ((db - lo) / (hi - lo)).clamp(0.0, 1.0) * rect.height();
        let cols = rect.width().max(1.0) as usize;
        let n = an.db.len();
        let mut pts = Vec::with_capacity(cols);
        for px in 0..cols {
            let ia = ((t0 + (t1 - t0) * px as f64 / cols as f64) / HOP_S) as usize;
            let ib = ((t0 + (t1 - t0) * (px + 1) as f64 / cols as f64) / HOP_S) as usize;
            if ia >= n {
                break;
            }
            let ib = ib.clamp(ia + 1, n);
            let v = an.db[ia..ib].iter().copied().fold(f32::MIN, f32::max);
            pts.push(Pos2::new(rect.left() + px as f32 + 0.5, y_of(v)));
        }
        outlined_path(painter, pts, Stroke::new(1.5, color::TEXT));
        let db = |v: f32| format!("{v:.0} dB").replace('-', "\u{2212}");
        let across = |y: f32| [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)];
        let yf = y_of(an.floor_db);
        dashed(painter, across(yf), 2.0, 2.0, 4.0);
        let at = Pos2::new(rect.left() + 8.0, yf + 4.0);
        let text = format!("Groove noise {}", db(an.floor_db));
        tags.push(Tag::new(painter, at, Align2::LEFT_TOP, text, color::TEXT, color::CANVAS));
        let yt = y_of(self.threshold_db);
        dashed(painter, across(yt), 1.5, 9.0, 5.0);
        let at = Pos2::new(rect.left() + 8.0, yt - 4.0);
        let text = format!("Threshold {}", db(self.threshold_db));
        tags.push(Tag::new(painter, at, Align2::LEFT_BOTTOM, text, color::TEXT, color::CANVAS));
    }
}

/// The drawn spectrogram and all it depends on, its size being that of the texture. The
/// opacity is not in the picture.
#[derive(Clone)]
struct SpectroPicture {
    /// Weak, so that it does not keep the side before; its address is not used again.
    of: Weak<Spectro>,
    view: (f64, f64),
    texture: egui::TextureHandle,
}

const SPECTRO_PICTURE: &str = "spectrogram picture";

/// The spectrogram between two times: one pixel column per visible time slice, logarithmic
/// frequency scale (low at the bottom), colors from `Spectro::color`.
pub(super) fn spectro_image(sp: &Spectro, (t0, t1): (f64, f64), [cols, rows]: [usize; 2]) -> egui::ColorImage {
    // One line per frequency band; the rows of the picture are copies of them.
    let mut lines = vec![color::CLEAR; cols * sp.rows];
    let mut loudest = vec![f32::MIN; sp.rows];
    for px in 0..cols {
        let ta = t0 + (t1 - t0) * px as f64 / cols as f64;
        let tb = t0 + (t1 - t0) * (px + 1) as f64 / cols as f64;
        let ca = ((ta / SPEC_HOP_S) as usize).min(sp.cols.saturating_sub(1));
        let cb = ((tb / SPEC_HOP_S) as usize).clamp(ca + 1, sp.cols.max(ca + 1)).min(sp.cols);
        loudest.iter_mut().for_each(|v| *v = f32::MIN);
        for slice in sp.db[ca * sp.rows..cb * sp.rows].chunks_exact(sp.rows) {
            for (v, db) in loudest.iter_mut().zip(slice) {
                *v = v.max(*db);
            }
        }
        for (b, v) in loudest.iter().enumerate().filter(|(_, v)| **v > -90.0) {
            lines[b * cols + px] = Spectro::color(*v);
        }
    }
    let mut pixels = Vec::with_capacity(cols * rows);
    for py in 0..rows {
        // Row 0 of the picture is the top = highest frequency.
        let b = ((rows - 1 - py) as f64 * (sp.rows - 1) as f64 / (rows - 1).max(1) as f64).round() as usize;
        pixels.extend_from_slice(&lines[b * cols..(b + 1) * cols]);
    }
    egui::ColorImage::new([cols, rows], pixels)
}

/// A line over the picture: on a dark line that is a point wider on both sides.
fn outlined_line(p: &Painter, points: [Pos2; 2], stroke: Stroke) {
    p.line_segment(points, Stroke::new(stroke.width + 2.0, color::CANVAS));
    p.line_segment(points, stroke);
}

/// Like `outlined_line` for a line with corners: the whole outline first and then the
/// whole line, so that no segment cuts into the one before.
fn outlined_path(p: &Painter, points: Vec<Pos2>, stroke: Stroke) {
    p.add(Shape::line(points.clone(), Stroke::new(stroke.width + 2.0, color::CANVAS)));
    p.add(Shape::line(points, stroke));
}

/// An outlined line in the text color, broken into dashes (or, when short, dots).
fn dashed(p: &Painter, [from, to]: [Pos2; 2], width: f32, dash: f32, gap: f32) {
    let length = from.distance(to);
    let along = (to - from) / length.max(1.0);
    for k in 0..(length / (dash + gap)).ceil() as usize {
        let a = k as f32 * (dash + gap);
        outlined_line(p, [from + along * a, from + along * (a + dash).min(length)], Stroke::new(width, color::TEXT));
    }
}

/// The frame of the selection, with a dark outline so that it shows on every color.
fn selection_frame(p: &Painter, rect: Rect) {
    for stroke in [Stroke::new(FRAME_W + 2.0, color::CANVAS), Stroke::new(FRAME_W, color::FOCUS)] {
        p.rect_stroke(rect, CornerRadius::ZERO, stroke, StrokeKind::Middle);
    }
}

/// A text over the picture, on a dark (or selection colored) backing.
struct Tag {
    rect: Rect,
    galley: Arc<Galley>,
    text: Color32,
    back: Color32,
}

impl Tag {
    fn new(p: &Painter, at: Pos2, align: Align2, text: String, color: Color32, back: Color32) -> Self {
        let galley = p.layout_no_wrap(text, theme::small(), color);
        let rect = align.anchor_size(at, galley.size() + 2.0 * TAG_PAD);
        Self { rect, galley, text: color, back }
    }

    fn paint(self, p: &Painter) {
        p.rect_filled(self.rect, CornerRadius::ZERO, self.back);
        p.galley(self.rect.min + TAG_PAD, self.galley, self.text);
    }
}

/// A boundary flag in the flag strip: a pennant attached to the boundary line,
/// pointing right (into the track) for a start and left for an end.
fn pennant(painter: &Painter, flag: &Flag, col: Color32, hot: bool) {
    let (y0, y1) = (flag.rect.top() + 3.0, flag.rect.bottom() - 3.0);
    let ym = (y0 + y1) / 2.0;
    let body = flag.rect.width() - PENNANT_TIP;
    let start = matches!(flag.handle, Handle::Start(_));
    let x = if start { flag.rect.left() } else { flag.rect.right() };
    let tip = PENNANT_TIP;
    let pts = if start {
        vec![Pos2::new(x, y0), Pos2::new(x + body, y0), Pos2::new(x + body + tip, ym), Pos2::new(x + body, y1), Pos2::new(x, y1)]
    } else {
        vec![Pos2::new(x - body - tip, ym), Pos2::new(x - body, y0), Pos2::new(x, y0), Pos2::new(x, y1), Pos2::new(x - body, y1)]
    };
    let stroke = if hot { Stroke::new(1.5, color::TEXT) } else { Stroke::NONE };
    painter.add(Shape::convex_polygon(pts, col, stroke));
    if let Some(g) = &flag.text {
        let left = if start { x } else { x - body } + PENNANT_PAD / 2.0;
        painter.galley(Pos2::new(left, ym - g.size().y / 2.0), g.clone(), color::CANVAS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `add` paints.
    fn paint(add: impl Fn(&egui::Painter)) -> Vec<Shape> {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| add(ui.painter()));
        out.textures_delta.clear();
        out.shapes.into_iter().map(|c| c.shape).collect()
    }

    #[test]
    fn a_frame_has_a_dark_outline() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(100.0, 50.0));
        let strokes: Vec<(Color32, f32, Rect)> = paint(|p| selection_frame(p, rect))
            .iter()
            .filter_map(|s| match s {
                Shape::Rect(r) if r.stroke.width > 0.0 => Some((r.stroke.color, r.stroke.width, r.rect)),
                _ => None,
            })
            .collect();
        assert_eq!(strokes, [(color::CANVAS, 4.0, rect), (color::FOCUS, 2.0, rect)]);
    }

    #[test]
    fn a_line_has_a_dark_outline_of_a_point_on_both_sides() {
        let points = [Pos2::new(10.0, 10.0), Pos2::new(10.0, 90.0)];
        let lines: Vec<(Color32, f32)> = paint(|p| outlined_line(p, points, Stroke::new(1.5, color::TEXT)))
            .iter()
            .filter_map(|s| match s {
                Shape::LineSegment { stroke, .. } => Some((stroke.color, stroke.width)),
                _ => None,
            })
            .collect();
        assert_eq!(lines, [(color::CANVAS, 3.5), (color::TEXT, 1.5)]);
    }
}
