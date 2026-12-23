//! The waveform workspace: overview, time ruler, boundary flags, the waveform /
//! spectrogram lane with the optional detection overlay, and the track labels.
//! Track starts are pennants pointing right, ends pennants pointing left, so they
//! differ by shape and direction as well as colour.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

use super::{Drag, Handle, PEAK_BLOCK, SPEC_HOP_S, SlicerApp, Spectro, fmt_ms, fmt_time, fmt_time_short};
use crate::detect::HOP_S;
use crate::ui::icons;
use crate::ui::theme::{self, alpha, color};
use crate::ui::widgets::Tone;

const OVERVIEW_H: f32 = 34.0;
const RULER_H: f32 = 18.0;
const FLAG_STRIP_H: f32 = 22.0;
const LABEL_STRIP_H: f32 = 26.0;
/// Width of the display controls (wave ↔ spectrum slider and the level toggle).
const DISPLAY_CTRL_W: f32 = 280.0;
/// Grab width of a flag, independent of its drawn size.
const FLAG_W: f32 = 62.0;
/// Grab distance around a boundary line.
const LINE_GRAB: f32 = 6.0;
/// Grab distance around a fault bracket (inside the lane).
const BRACKET_GRAB: f32 = 7.0;

impl SlicerApp {
    pub(super) fn wave_area(&mut self, ui: &mut Ui) {
        let full = ui.available_rect_before_wrap();
        ui.allocate_rect(full, Sense::hover());
        let painter = ui.painter_at(full);
        painter.rect_filled(full, 0.0, color::CANVAS);

        let inner = full.shrink2(Vec2::new(12.0, 10.0));
        // The display controls sit right of the overview, at the picture they change.
        let ctrl_w = DISPLAY_CTRL_W.min(inner.width() * 0.5);
        let overview = Rect::from_min_size(inner.min, Vec2::new(inner.width() - ctrl_w - 10.0, OVERVIEW_H));
        let controls = Rect::from_min_size(Pos2::new(overview.right() + 10.0, inner.top()), Vec2::new(ctrl_w, OVERVIEW_H));
        let ruler = Rect::from_min_size(Pos2::new(inner.left(), overview.bottom() + 8.0), Vec2::new(inner.width(), RULER_H));
        let flags = Rect::from_min_size(Pos2::new(inner.left(), ruler.bottom()), Vec2::new(inner.width(), FLAG_STRIP_H));
        let labels = Rect::from_min_max(Pos2::new(inner.left(), (inner.bottom() - LABEL_STRIP_H).max(flags.bottom() + 40.0)), inner.max);
        let lane = Rect::from_min_max(Pos2::new(inner.left(), flags.bottom()), Pos2::new(inner.right(), labels.top()));

        let dur = self.duration();
        self.overview_ui(ui, overview, dur);
        self.display_controls(ui, controls);
        self.clamp_view();
        let (t0, t1) = (self.view_start, self.view_start + self.view_len);
        let x_of = |t: f64| lane.left() + ((t - t0) / (t1 - t0)) as f32 * lane.width();
        let t_of = |x: f32| t0 + ((x - lane.left()) / lane.width()) as f64 * (t1 - t0);

        // Ruler and faint grid.
        let px_per_s = lane.width() as f64 / (t1 - t0);
        let step = [0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0]
            .into_iter()
            .find(|s| s * px_per_s >= 90.0)
            .unwrap_or(1200.0);
        painter.rect_filled(lane, CornerRadius::same(4), color::CANVAS);
        let mut t = (t0 / step).ceil() * step;
        while t <= t1 {
            let x = x_of(t);
            painter.line_segment([Pos2::new(x, ruler.bottom() - 5.0), Pos2::new(x, ruler.bottom())], Stroke::new(1.0, color::EDGE));
            painter.text(Pos2::new(x + 4.0, ruler.center().y - 2.0), Align2::LEFT_CENTER, fmt_time_short(t, step), theme::small(), color::DIM);
            painter.line_segment([Pos2::new(x, lane.top()), Pos2::new(x, lane.bottom())], Stroke::new(1.0, alpha(color::TEXT, 0.035)));
            t += step;
        }

        let slices = self.slices();
        // The selected track is tinted; pauses and the parts outside the music are shaded.
        if let Some((s, e)) = self.selected.and_then(|i| slices.get(i)).copied() {
            let (a, b) = (x_of(s).max(lane.left()), x_of(e).min(lane.right()));
            if b > a {
                painter.rect_filled(Rect::from_x_y_ranges(a..=b, lane.y_range()), 0.0, alpha(color::ACCENT, 0.07));
                painter.rect_filled(Rect::from_x_y_ranges(a..=b, labels.y_range()), CornerRadius::same(3), alpha(color::ACCENT, 0.10));
            }
        }
        let mut outside = vec![(0.0, self.side_start), (self.side_end, dur)];
        outside.extend(slices.windows(2).map(|w| (w[0].1, w[1].0)));
        for (a, b) in outside {
            let (xa, xb) = (x_of(a).max(lane.left()), x_of(b).min(lane.right()));
            if xb > xa {
                painter.rect_filled(Rect::from_x_y_ranges(xa..=xb, lane.y_range()), 0.0, alpha(Color32::BLACK, 0.38));
            }
        }
        if self.show_level {
            // Detected pauses (from where the pause begins to the cut), by how sure they are.
            for (k, c) in self.cuts.iter().enumerate() {
                if c.manual {
                    continue;
                }
                let (xa, xb) = (x_of(c.gap_start).max(lane.left()), x_of(c.pos).min(lane.right()));
                if xb > xa {
                    let tone = self.track_status(k + 1, c.pos).0;
                    painter.rect_filled(Rect::from_x_y_ranges(xa..=xb, lane.y_range()), 0.0, alpha(tone.color(), 0.16));
                }
            }
        }

        // Waveform and spectrogram, blended by the slider above, and the level overlay.
        // Left half of the slider fades the spectrogram in, right half the wave out.
        if self.spectro_mix > 0.0 {
            self.draw_spectro(ui, lane, t0, t1, (self.spectro_mix * 2.0).min(1.0));
        }
        if self.spectro_mix < 1.0 {
            self.draw_wave(&painter, lane, t0, t1, 1.0 - self.spectro_mix);
        }
        if self.show_level {
            self.draw_level(&painter, lane, t0, t1);
        }
        self.draw_fault_areas(ui, lane, t0, t1);

        // Interaction over flags, lane and labels.
        let area = Rect::from_min_max(flags.min, labels.max);
        let resp = ui.interact(area, ui.scope_id().with("wave"), Sense::click_and_drag());
        let handles: Vec<(Handle, f64)> = slices.iter().enumerate().flat_map(|(i, r)| [(Handle::Start(i), r.0), (Handle::End(i), r.1)]).collect();
        // Start flags hang right of their line, end flags left, so close markers can
        // each be grabbed by their own flag.
        let flag_rect = |h: Handle, t: f64| -> Rect {
            let x = x_of(t);
            match h {
                Handle::Start(_) => Rect::from_min_size(Pos2::new(x, flags.top()), Vec2::new(FLAG_W, FLAG_STRIP_H)),
                Handle::End(_) => Rect::from_min_size(Pos2::new(x - FLAG_W, flags.top()), Vec2::new(FLAG_W, FLAG_STRIP_H)),
            }
        };
        let near = |p: Pos2| -> Option<Handle> {
            if let Some((h, _)) = handles.iter().rev().find(|(h, t)| flag_rect(*h, *t).expand(2.0).contains(p)) {
                return Some(*h);
            }
            if p.y > lane.bottom() {
                return None;
            }
            handles
                .iter()
                .map(|(h, t)| (*h, (x_of(*t) - p.x).abs()))
                .filter(|(_, d)| *d <= LINE_GRAB)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(h, _)| h)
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
            let tip = match h {
                Handle::Start(0) => "Start of track 01 – drag to move".to_string(),
                Handle::Start(i) => format!("Start of track {:02} – drag to move, right-click to join it with track {:02}", i + 1, i),
                Handle::End(i) => format!("End of track {:02} – drag to move", i + 1),
            };
            resp.clone().on_hover_text_at_pointer(tip);
        }
        if let Some((i, end)) = hover_bracket {
            let tip = format!(
                "{} of fault {:02} – drag to adjust; zoom in with the mouse wheel for single milliseconds",
                if end { "End" } else { "Start" },
                i + 1
            );
            resp.clone().on_hover_text_at_pointer(tip);
        } else if let Some(i) = hover.is_none().then(|| resp.hover_pos().and_then(fault_at)).flatten() {
            resp.clone().on_hover_text_at_pointer(format!("Fault {:02} – click: select it and put the playhead 5 s before it", i + 1));
        }
        if hover.is_some() || hover_bracket.is_some() || matches!(self.drag, Some(Drag::Handle(_) | Drag::Bracket { .. })) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        } else if shift && resp.hover_pos().is_some_and(|p| lane.contains(p)) || matches!(self.drag, Some(Drag::NewFault { .. })) {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        if resp.drag_started() {
            if let Some(p) = resp.interact_pointer_pos() {
                self.drag = Some(match (near_bracket(p), near(p)) {
                    (Some((i, end)), _) => Drag::Bracket { i, end },
                    (None, Some(h)) => Drag::Handle(h),
                    (None, None) if shift && lane.contains(p) => {
                        let t = t_of(p.x).clamp(0.0, dur);
                        Drag::NewFault { anchor: t, to: t }
                    }
                    (None, None) => Drag::Pan { view_start: self.view_start, x: p.x },
                });
            }
        }
        if resp.dragged() {
            if let (Some(p), Some(d)) = (resp.interact_pointer_pos(), self.drag) {
                let t = t_of(p.x).clamp(0.0, dur);
                match d {
                    Drag::Pan { view_start, x } => {
                        self.view_start = view_start - ((p.x - x) / lane.width()) as f64 * self.view_len;
                        self.clamp_view();
                    }
                    Drag::Bracket { i, end } => {
                        if i < self.faults.len() {
                            self.set_fault_edge(i, end, t);
                            self.selected_fault = Some(i);
                        }
                    }
                    Drag::NewFault { anchor, .. } => self.drag = Some(Drag::NewFault { anchor, to: t }),
                    Drag::Handle(Handle::Start(i)) => {
                        // A start marker may not cross the previous end or its own end.
                        let slices = self.slices();
                        let my_end = slices.get(i).map(|r| r.1).unwrap_or(self.side_end);
                        let prev_end = if i == 0 { 0.0 } else { slices.get(i - 1).map(|r| r.1).unwrap_or(0.0) };
                        let t = t.max(prev_end).min(my_end - 0.2).max(0.0);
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
                        let t = t.min(next_start).max(my_start + 0.2);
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
            match self.drag {
                Some(Drag::Bracket { i, end }) => self.record_drag(format!("Fault {:02} {} moved", i + 1, if end { "end" } else { "start" })),
                Some(Drag::NewFault { anchor, to }) if (to - anchor).abs() >= 0.005 => self.add_fault(anchor, to),
                _ => {}
            }
            if let Some(Drag::Handle(h)) = self.drag {
                let label = match h {
                    Handle::Start(i) => format!("Start flag of track {:02} moved", i + 1),
                    Handle::End(i) => format!("End flag of track {:02} moved", i + 1),
                };
                self.record_drag(label);
            }
            self.drag = None;
        }
        if resp.double_clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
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
                    None => {
                        let t = t_of(p.x).clamp(0.0, dur);
                        let track = self.track_at(t);
                        self.select_track(track, false);
                        if self.player.is_playing() {
                            self.player.play_range(t, None);
                        } else {
                            self.player.seek(t);
                        }
                    }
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

        // Boundaries, flags, labels and the playhead on top, with the view after input.
        let (t0, t1) = (self.view_start, self.view_start + self.view_len);
        let x_of = |t: f64| lane.left() + ((t - t0) / (t1 - t0)) as f32 * lane.width();
        let slices = self.slices();
        let sel = self.selected;
        let in_view = |x: f32| (lane.left() - 0.5..=lane.right() + 0.5).contains(&x);
        // Unselected flags first, so the selected track's flags with times stay on top.
        let mut order: Vec<(Handle, f64)> = slices.iter().enumerate().flat_map(|(i, r)| [(Handle::Start(i), r.0), (Handle::End(i), r.1)]).collect();
        order.sort_by_key(|(h, _)| {
            let i = match h {
                Handle::Start(i) | Handle::End(i) => *i,
            };
            (sel == Some(i)) as u8 * 2 + (hover == Some(*h)) as u8
        });
        for (h, t) in order {
            let x = x_of(t);
            if !in_view(x) {
                continue;
            }
            let (i, start) = match h {
                Handle::Start(i) => (i, true),
                Handle::End(i) => (i, false),
            };
            let col = color::LABEL;
            let selected = sel == Some(i);
            let hot = hover == Some(h) || matches!(self.drag, Some(Drag::Handle(d)) if d == h);
            let line_w = if selected || hot { 2.0 } else { 1.0 };
            let line_col = if selected || hot { col } else { alpha(col, 0.7) };
            painter.line_segment([Pos2::new(x, flags.top() + 3.0), Pos2::new(x, lane.bottom())], Stroke::new(line_w, line_col));
            let text = (selected || hot).then(|| fmt_time(t));
            pennant(&painter, x, flags, start, col, text, hot);
        }

        self.draw_brackets(&painter, lane, x_of, hover_bracket);

        // Track number and title below the waveform; the symbol says how sure the start is.
        for (i, (s, e)) in slices.iter().enumerate() {
            let lx = x_of(*s).max(lane.left());
            let rx = x_of(*e).min(lane.right());
            if rx - lx < 12.0 || lx > lane.right() - 20.0 {
                continue;
            }
            let selected = sel == Some(i);
            let chip = Rect::from_min_size(Pos2::new(lx + 3.0, labels.center().y - 9.0), Vec2::new(26.0, 18.0));
            let (fill, text_col) = if selected { (color::ACCENT, color::CANVAS) } else { (color::BUTTON, color::TEXT) };
            painter.rect_filled(chip, CornerRadius::same(3), fill);
            painter.text(chip.center(), Align2::CENTER_CENTER, format!("{:02}", i + 1), theme::small(), text_col);
            let (tone, _, _) = self.track_status(i, *s);
            let mut x = chip.right() + 6.0;
            if matches!(tone, Tone::Warning | Tone::Manual) && rx - x > 16.0 {
                painter.text(Pos2::new(x, labels.center().y), Align2::LEFT_CENTER, tone.icon(), theme::small(), tone.color());
                x += 16.0;
            }
            let room = rx - x - 6.0;
            if room > 24.0 {
                let title = self.titles.get(i).cloned().unwrap_or_default();
                let col = if selected { color::TEXT } else { color::DIM };
                let mut job = egui::text::LayoutJob::simple_singleline(title, theme::small(), col);
                job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                let g = ui.painter().layout_job(job);
                painter.galley(Pos2::new(x, labels.center().y - g.size().y / 2.0), g, col);
            }
        }

        // Playhead.
        let x = x_of(self.player.position());
        if in_view(x) {
            painter.line_segment([Pos2::new(x, flags.top()), Pos2::new(x, lane.bottom())], Stroke::new(1.5, color::TEXT));
            let y = ruler.bottom();
            painter.add(Shape::convex_polygon(
                vec![Pos2::new(x - 5.0, y - 7.0), Pos2::new(x + 5.0, y - 7.0), Pos2::new(x, y)],
                color::TEXT,
                Stroke::NONE,
            ));
        }
        // Time under the pointer.
        if let Some(p) = resp.hover_pos().filter(|p| lane.contains(*p)) {
            let text = fmt_time(t_of(p.x));
            let g = ui.painter().layout_no_wrap(text, theme::small(), color::TEXT);
            let r = Rect::from_min_size(Pos2::new(p.x + 8.0, lane.top() + 6.0), g.size() + Vec2::new(10.0, 4.0));
            painter.rect_filled(r, CornerRadius::same(3), alpha(color::CANVAS, 0.85));
            painter.galley(r.min + Vec2::new(5.0, 2.0), g, color::TEXT);
        }
        if self.show_level {
            painter.text(Pos2::new(lane.right() - 8.0, lane.bottom() - 6.0), Align2::RIGHT_BOTTOM, "Level (click-proof)", theme::small(), color::DIM);
        }
    }

    /// The faults in the lane: a part left out is tinted and hatched, a part only
    /// marked is a faint tint; the brackets come later, on top.
    fn draw_fault_areas(&self, ui: &Ui, lane: Rect, t0: f64, t1: f64) {
        let x_of = |t: f64| lane.left() + ((t - t0) / (t1 - t0)) as f32 * lane.width();
        for (i, f) in self.faults.iter().enumerate() {
            let (xa, xb) = (x_of(f.start).max(lane.left()), x_of(f.end).min(lane.right()));
            if xb < lane.left() || xa > lane.right() {
                continue;
            }
            let r = Rect::from_x_y_ranges(xa..=xb.max(xa + 2.0), lane.y_range());
            let sel = self.selected_fault == Some(i);
            let fill = match (f.remove, sel) {
                (true, true) => alpha(color::TEXT, 0.30),
                (true, false) => alpha(color::TEXT, 0.20),
                (false, _) => alpha(color::TEXT, 0.07),
            };
            let p = ui.painter_at(r);
            p.rect_filled(r, 0.0, fill);
            if f.remove {
                // Diagonal hatching: "this part is cut out", not only by colour.
                let h = r.height();
                let mut x = r.left() - h;
                while x < r.right() {
                    p.line_segment([Pos2::new(x, r.bottom()), Pos2::new(x + h, r.top())], Stroke::new(1.0, alpha(color::TEXT, 0.35)));
                    x += 10.0;
                }
            }
            // The selected skip: a dashed line at every turn, from the first play (one turn
            // before the mark) to its end, so the repeating stretches can be compared.
            if let (true, Some(lag)) = (sel, f.lag()) {
                let n = (f.len() / lag).round() as usize;
                let lp = ui.painter_at(lane);
                let mut prev_x = None;
                for k in 0..=n + 1 {
                    let t = f.start + (k as f64 - 1.0) * lag;
                    let x = x_of(t);
                    if (lane.left()..=lane.right()).contains(&x) {
                        let mut y = lane.top();
                        while y < lane.bottom() {
                            lp.line_segment([Pos2::new(x, y), Pos2::new(x, (y + 5.0).min(lane.bottom()))], Stroke::new(1.0, alpha(color::TEXT, 0.55)));
                            y += 9.0;
                        }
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
                            lp.text(Pos2::new(cx, lane.top() + 6.0), Align2::CENTER_TOP, label, theme::small(), color::TEXT);
                        }
                    }
                    prev_x = Some(x);
                }
            }
            if r.width() > 30.0 {
                let chip = Rect::from_min_size(Pos2::new(r.left() + 4.0, r.bottom() - 22.0), Vec2::new(26.0, 18.0));
                p.rect_filled(chip, CornerRadius::same(3), if sel { color::TEXT } else { color::BUTTON });
                p.text(chip.center(), Align2::CENTER_CENTER, format!("{:02}", i + 1), theme::small(), if sel { color::CANVAS } else { color::TEXT });
            }
        }
    }

    /// Fault brackets: "[" at the start and "]" at the end, over the full lane height.
    /// The selected fault and the hovered or dragged bracket show their time to the
    /// millisecond. A fault being marked with Shift+drag is shown with its length.
    fn draw_brackets(&self, painter: &egui::Painter, lane: Rect, x_of: impl Fn(f64) -> f32, hover: Option<(usize, bool)>) {
        let in_view = |x: f32| (lane.left() - 0.5..=lane.right() + 0.5).contains(&x);
        let mut tags = Vec::new();
        for (i, f) in self.faults.iter().enumerate() {
            let sel = self.selected_fault == Some(i);
            for (t, end) in [(f.start, false), (f.end, true)] {
                let x = x_of(t);
                if !in_view(x) {
                    continue;
                }
                let hot = hover == Some((i, end)) || matches!(self.drag, Some(Drag::Bracket { i: d, end: e }) if d == i && e == end);
                let col = if f.remove || sel || hot { color::TEXT } else { alpha(color::TEXT, 0.7) };
                let width = if hot || sel { 2.5 } else { 1.5 };
                let dir = if end { -1.0 } else { 1.0 };
                let (top, bottom) = (lane.top() + 1.0, lane.bottom() - 1.0);
                let serif = if hot || sel { 9.0 } else { 6.0 };
                let stroke = Stroke::new(width, col);
                painter.line_segment([Pos2::new(x, top), Pos2::new(x, bottom)], stroke);
                painter.line_segment([Pos2::new(x, top), Pos2::new(x + dir * serif, top)], stroke);
                painter.line_segment([Pos2::new(x, bottom), Pos2::new(x + dir * serif, bottom)], stroke);
                if hot || sel {
                    let g = painter.layout_no_wrap(fmt_ms(t), theme::small(), color::CANVAS);
                    let w = g.size().x + 10.0;
                    // Inside the region; on a fault narrower than the tag, the end's time
                    // goes outside, right of its bracket, so it never covers the start's.
                    let narrow = x_of(f.end) - x_of(f.start) < w + 4.0;
                    let left = if !end { x + 2.0 } else if narrow { x + 2.0 } else { x - w - 2.0 };
                    // The end's time sits one row lower, so both stay readable on a short fault.
                    let y = if end { top + 26.0 } else { top + 4.0 };
                    let tag = Rect::from_min_size(Pos2::new(left, y), Vec2::new(w, g.size().y + 4.0));
                    tags.push((tag, g));
                }
            }
        }
        // The time tags last, so no bracket line runs through them.
        for (tag, g) in tags {
            painter.rect_filled(tag, CornerRadius::same(3), color::TEXT);
            painter.galley(tag.min + Vec2::new(5.0, 2.0), g, color::CANVAS);
        }
        if let Some(Drag::NewFault { anchor, to }) = self.drag {
            let (a, b) = (x_of(anchor.min(to)), x_of(anchor.max(to)));
            let r = Rect::from_x_y_ranges(a.max(lane.left())..=b.min(lane.right()).max(a + 1.0), lane.y_range());
            painter.rect_filled(r, 0.0, alpha(color::TEXT, 0.25));
            painter.rect_stroke(r, 0.0, Stroke::new(1.5, color::TEXT), StrokeKind::Inside);
            let g = painter.layout_no_wrap(format!("{:.3} s", (to - anchor).abs()), theme::small(), color::CANVAS);
            let tag = Rect::from_min_size(Pos2::new(r.left() + 2.0, lane.top() + 4.0), g.size() + Vec2::new(10.0, 4.0));
            painter.rect_filled(tag, CornerRadius::same(3), color::TEXT);
            painter.galley(tag.min + Vec2::new(5.0, 2.0), g, color::CANVAS);
        }
    }

    /// The spectrogram in the lane as one image (not single cells, which would be far
    /// too many draw calls): one pixel column per visible time slice, logarithmic
    /// frequency scale (low at the bottom), colors from `Spectro::color`.
    /// One slider from the waveform to the spectrogram (both in between), and the level
    /// overlay of the track splitting.
    fn display_controls(&mut self, ui: &mut Ui, rect: Rect) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let ui = &mut child;
        ui.spacing_mut().item_spacing.x = 4.0;
        let has = self.audio.is_some();
        ui.add_enabled_ui(has, |ui| {
            let level = ui
                .add(egui::Button::selectable(self.show_level, icons::label(icons::LEVEL, "Level")))
                .on_hover_text("Level overlay: the click-proof level curve the tracks are split with, the groove noise, the threshold and the pauses found.");
            if level.clicked() {
                self.show_level = !self.show_level;
            }
            ui.add_space(6.0);
            let tip = "Drag between the waveform (left) and the spectrogram (right); in the middle you see both, as in iZotope RX.                 The waveform shows thumps and clicks best, the spectrogram hum, crackle and where the music is.";
            let spec = ui.add(egui::Button::selectable(self.spectro_mix >= 1.0, "Spectrum")).on_hover_text("Spectrogram only");
            if spec.clicked() {
                self.spectro_mix = 1.0;
                self.save_window();
            }
            let avail = (ui.available_width() - 50.0).clamp(40.0, 110.0);
            ui.spacing_mut().slider_width = avail;
            let r = ui.add(egui::Slider::new(&mut self.spectro_mix, 0.0..=1.0).show_value(false)).on_hover_text(tip);
            if r.double_clicked() {
                self.spectro_mix = 0.5;
            }
            // Released, clicked or stepped with a key; not on every step of a drag.
            if r.drag_stopped() || r.clicked() || (r.changed() && !ui.input(|i| i.pointer.any_down())) {
                self.save_window();
            }
            let wave = ui.add(egui::Button::selectable(self.spectro_mix <= 0.0, "Wave")).on_hover_text("Waveform only");
            if wave.clicked() {
                self.spectro_mix = 0.0;
                self.save_window();
            }
        });
    }

    fn draw_spectro(&self, ui: &mut Ui, rect: Rect, t0: f64, t1: f64, opacity: f32) {
        let Some(sp) = &self.spectro else { return };
        if rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }
        let cols = rect.width().max(1.0) as usize;
        let rows = rect.height().max(1.0) as usize;
        let mut pixels = vec![Color32::TRANSPARENT; cols * rows];
        for px in 0..cols {
            let ta = t0 + (t1 - t0) * px as f64 / cols as f64;
            let tb = t0 + (t1 - t0) * (px + 1) as f64 / cols as f64;
            let ca = ((ta / SPEC_HOP_S) as usize).min(sp.cols.saturating_sub(1));
            let cb = ((tb / SPEC_HOP_S) as usize).clamp(ca + 1, sp.cols.max(ca + 1));
            for py in 0..rows {
                // Row 0 of the picture is the top = highest frequency.
                let b = ((rows - 1 - py) as f64 * (sp.rows - 1) as f64 / (rows - 1).max(1) as f64).round() as usize;
                let mut v = f32::MIN;
                for c in ca..cb.min(sp.cols) {
                    v = v.max(sp.db[c * sp.rows + b]);
                }
                if v <= -90.0 {
                    continue;
                }
                pixels[py * cols + px] = Spectro::color(v);
            }
        }
        let image = egui::ColorImage::new([cols, rows], pixels);
        let texture = ui.ctx().load_texture("spectrogram", image, egui::TextureOptions::NEAREST);
        let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
        let painter = ui.painter_at(rect);
        painter.image(texture.id(), rect, uv, Color32::WHITE.gamma_multiply(opacity));
        if opacity > 0.4 {
            painter.text(Pos2::new(rect.left() + 6.0, rect.bottom() - 4.0), Align2::LEFT_BOTTOM, "100 Hz", theme::small(), color::TEXT);
            painter.text(Pos2::new(rect.left() + 6.0, rect.top() + 4.0), Align2::LEFT_TOP, "10 kHz", theme::small(), color::TEXT);
        }
    }

    fn overview_ui(&mut self, ui: &mut Ui, rect: Rect, dur: f64) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(4), color::CANVAS);
        let Some(peaks) = &self.peaks else { return };
        let n = peaks.data.len();
        let cols = rect.width().max(1.0) as usize;
        let mid = rect.center().y;
        let h = rect.height() / 2.0 - 3.0;
        let x_of = |t: f64| rect.left() + (t / dur) as f32 * rect.width();
        if let Some((s, e)) = self.selected.and_then(|i| self.slices().get(i).copied()) {
            painter.rect_filled(Rect::from_x_y_ranges(x_of(s)..=x_of(e), rect.y_range()), 0.0, alpha(color::ACCENT, 0.14));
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
            painter.rect_filled(Rect::from_x_y_ranges(a..=b, rect.bottom() - 10.0..=rect.bottom() - 1.0), 0.0, color::TEXT);
        }
        for (s, _) in self.slices() {
            let x = x_of(s);
            painter.line_segment([Pos2::new(x, rect.top() + 2.0), Pos2::new(x, rect.bottom() - 2.0)], Stroke::new(1.0, alpha(color::LABEL, 0.8)));
        }
        let view = Rect::from_x_y_ranges(x_of(self.view_start)..=x_of(self.view_start + self.view_len).max(x_of(self.view_start) + 3.0), rect.y_range());
        painter.rect_filled(view, CornerRadius::same(3), alpha(color::TEXT, 0.06));
        painter.rect_stroke(view, CornerRadius::same(3), Stroke::new(1.0, color::ACCENT), StrokeKind::Inside);
        let px = x_of(self.player.position());
        painter.line_segment([Pos2::new(px, rect.top()), Pos2::new(px, rect.bottom())], Stroke::new(1.0, color::TEXT));
        let resp = ui.interact(rect, ui.scope_id().with("overview"), Sense::click_and_drag()).on_hover_text("Click or drag to move the view");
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

    fn draw_level(&self, painter: &egui::Painter, rect: Rect, t0: f64, t1: f64) {
        let Some(an) = &self.analysis else { return };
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
        painter.add(Shape::line(pts, Stroke::new(1.5, color::TEXT)));
        let yf = y_of(an.floor_db);
        painter.extend(Shape::dashed_line(&[Pos2::new(rect.left(), yf), Pos2::new(rect.right(), yf)], Stroke::new(1.0, color::DIM), 4.0, 4.0));
        painter.text(Pos2::new(rect.left() + 70.0, yf - 2.0), Align2::LEFT_BOTTOM, format!("Groove noise {:.0} dB", an.floor_db), theme::small(), color::DIM);
        let yt = y_of(self.threshold_db);
        painter.line_segment([Pos2::new(rect.left(), yt), Pos2::new(rect.right(), yt)], Stroke::new(1.5, color::TEXT));
        painter.text(Pos2::new(rect.left() + 70.0, yt - 2.0), Align2::LEFT_BOTTOM, format!("Threshold {:.0} dB", self.threshold_db), theme::small(), color::TEXT);
    }
}

/// A boundary flag in the flag strip: a pennant attached to the boundary line,
/// pointing right (into the track) for a start and left for an end. With `text`
/// (selected track or hovered flag) it widens to show the time.
fn pennant(painter: &egui::Painter, x: f32, strip: Rect, start: bool, col: Color32, text: Option<String>, hot: bool) {
    let (y0, y1) = (strip.top() + 3.0, strip.bottom() - 3.0);
    let ym = (y0 + y1) / 2.0;
    let galley = text.map(|t| painter.layout_no_wrap(t, theme::small(), color::CANVAS));
    let body = galley.as_ref().map(|g| g.size().x + 12.0).unwrap_or(9.0);
    let tip = 5.0;
    let pts = if start {
        vec![Pos2::new(x, y0), Pos2::new(x + body, y0), Pos2::new(x + body + tip, ym), Pos2::new(x + body, y1), Pos2::new(x, y1)]
    } else {
        vec![Pos2::new(x - body - tip, ym), Pos2::new(x - body, y0), Pos2::new(x, y0), Pos2::new(x, y1), Pos2::new(x - body, y1)]
    };
    let stroke = if hot { Stroke::new(1.5, color::TEXT) } else { Stroke::NONE };
    painter.add(Shape::convex_polygon(pts, col, stroke));
    if let Some(g) = galley {
        let left = if start { x + 6.0 } else { x - body + 6.0 };
        painter.galley(Pos2::new(left, ym - g.size().y / 2.0), g, color::CANVAS);
    }
}
