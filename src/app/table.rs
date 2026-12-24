//! The track table below the waveform (docs/DESIGN.md, "Layout"): the actions on the
//! selected track once on top, then a row for each track, where title and times are
//! typed. Built from the shared components in `crate::ui`.

use eframe::egui::{self, Id, Rect, ScrollArea, Ui, UiBuilder, Vec2};

use super::{SlicerApp, fmt_time};
use crate::ui::icons;
use crate::ui::theme::{metric, space};
use crate::ui::widgets::{self as w, Kind};

/// The room left of the table inside the waveform area; on the right the table keeps
/// its own, for the scrollbar.
pub(super) const MARGIN_LEFT: f32 = space::M;
/// A waveform area narrower than this has narrow columns.
const NARROW_AREA: f32 = 800.0;

/// An action of the title bar, done after the rows have applied what was typed.
#[derive(Clone, Copy)]
enum Action {
    Play,
    Transition,
    Show,
    Split,
    Join,
}

/// Column ranges (x from, x to) of the table, from the left edge of a row. The title
/// takes what the others leave.
struct Columns {
    num: (f32, f32),
    title: (f32, f32),
    start: (f32, f32),
    end: (f32, f32),
    length: (f32, f32),
    check: (f32, f32),
    /// No room for the words of a mark: it shows its icon only.
    icon_only: bool,
}

impl Columns {
    /// `fitted` are the widths of the time and length columns in a narrow table: no
    /// wider than their texts, so that the title gets the rest.
    fn new(width: f32, narrow: bool, fitted: (f32, f32)) -> Self {
        let (num, (time, length), check, gap) = if narrow { (22.0, fitted, 24.0, 2.0) } else { (32.0, (84.0, 72.0), 108.0, space::S) };
        let title = (width - num - 2.0 * time - length - check - 5.0 * gap).max(0.0);
        let mut x = 0.0;
        let mut take = |w: f32| {
            let range = (x, x + w);
            x += w + gap;
            range
        };
        Self { num: take(num), title: take(title), start: take(time), end: take(time), length: take(length), check: take(check), icon_only: narrow }
    }
}

/// What the track table showed in the frame before.
#[derive(Default)]
pub(super) struct TableView {
    /// Where rows were, without the scrollbar and any empty room below them.
    rows: Option<Rect>,
    /// The last press began on a row.
    on_row: bool,
    offset: f32,
    /// How high the rows' viewport was.
    height: f32,
    /// The selected track, if its row was in view.
    shown: Option<usize>,
    /// Until this time a click on a row may still get its second one.
    held_until: f64,
}

impl SlicerApp {
    pub(super) fn track_table(&mut self, ui: &mut Ui) {
        // The bar of the floating scrollbar, so that it never lies over a column.
        let gutter = space::S;
        let width = ui.available_width() - gutter;
        let narrow = ui.available_width() + MARGIN_LEFT < NARROW_AREA;
        if ui.ctx().content_rect().height() < metric::TINY_WINDOW {
            ui.spacing_mut().item_spacing.y = 2.0;
        }
        let slices = self.slices();
        let widest = |times: &mut dyn Iterator<Item = f64>| times.map(|t| w::text_width(ui, &fmt_time(t))).fold(0.0, f32::max).ceil();
        let time = widest(&mut slices.iter().flat_map(|r| [r.0, r.1])) + 2.0 * w::CELL_PAD + 1.0;
        let length = widest(&mut slices.iter().map(|r| r.1 - r.0)) + w::CELL_PAD;
        let cols = Columns::new(width, narrow, (time, length));

        let action = self.track_actions(ui, &slices);
        w::table_head(ui, width, &[
            (cols.num.1 - w::CELL_PAD, "#", true),
            (cols.title.0 + w::CELL_PAD, "Title", false),
            (cols.start.0 + w::CELL_PAD, "Start", false),
            (cols.end.0 + w::CELL_PAD, "End", false),
            (cols.length.0 + w::CELL_PAD, "Length", false),
        ]);

        let mut select = None;
        let mut typed_start = None;
        let mut typed_end = None;
        let mut title_edited = None;
        let mut check = None;
        let mut zoom = None;
        let focus_title = std::mem::take(&mut self.focus_title_once);

        // Whole rows only: scrolled to the end, none is cut through under the head and
        // the last one stays clear of the footer.
        let rows = (ui.available_height() / metric::ROW_H + 0.01).floor().max(1.0) * metric::ROW_H;
        // A table that got lower keeps the selected row, if that was in view.
        let lower = rows < self.table_view.height - 0.5;
        if lower && self.selected.is_some() && self.table_view.shown == self.selected {
            self.scroll_table_to = self.selected;
        }
        // The rows stay under the pointer while a second click may follow, so that it
        // means the row of the first one. What is to come into view does so after that.
        let delay = ui.ctx().options(|o| o.input_options.max_double_click_delay);
        // What counts is where the press began: a drag of the scrollbar that drifts over
        // the rows stays a drag of the scrollbar. The frame of the release has no
        // origin any more, and a quick press and release has none at all.
        let (now, pressed, down, dragging, wheel) = ui.input(|i| {
            let in_this_frame = i.events.iter().find_map(|e| match e {
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } => Some(*pos),
                _ => None,
            });
            let down = i.pointer.primary_down() || i.pointer.primary_released();
            let dragging = i.pointer.is_decidedly_dragging();
            (i.time, i.pointer.press_origin().or(in_this_frame), down, dragging, i.smooth_scroll_delta() != Vec2::ZERO)
        });
        if let Some(p) = pressed {
            self.table_view.on_row = self.table_view.rows.is_some_and(|r| r.contains(p));
            if !self.table_view.on_row {
                self.table_view.held_until = 0.0;
            }
        }
        // A drag is no click: a finger scrolls the table by its rows, and flicks it.
        if dragging {
            self.table_view.on_row = false;
            self.table_view.held_until = 0.0;
        }
        if down && self.table_view.on_row {
            self.table_view.held_until = now + delay;
        }
        // (A clock that started again holds nothing.)
        let left = self.table_view.held_until - now;
        let held = left > 0.0 && left < 2.0 * delay && !wheel && !lower;
        let mut area = ScrollArea::vertical().max_height(rows).min_scrolled_height(rows).auto_shrink([false, false]);
        if held {
            area = area.animated(false).vertical_scroll_offset(self.table_view.offset);
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        let scroll_to = if held { None } else { self.scroll_table_to.take() };
        let mut shown = None;
        let out = area.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, (s, e)) in slices.iter().copied().enumerate() {
                let n = i + 1;
                let selected = self.selected == Some(i);
                let (row, resp) = w::table_row(ui, width, &format!("Track {n}"), selected);
                if scroll_to == Some(i) {
                    resp.scroll_to_me(None);
                }
                if selected && ui.clip_rect().contains(row.center()) {
                    shown = Some(i);
                }
                if resp.clicked() {
                    select = Some(i);
                }
                if resp.double_clicked() {
                    zoom = Some((s, e));
                }
                let framed = selected || ui.rect_contains_pointer(row);
                let cell = |r: (f32, f32)| Rect::from_x_y_ranges(row.left() + r.0..=row.left() + r.1, row.shrink2(Vec2::new(0.0, 2.0)).y_range());
                let mut ui = ui.new_child(UiBuilder::new().id_salt(("row", i)).max_rect(row));
                w::cell_text(&ui, cell(cols.num), &format!("{n:02}"), true, selected, true);

                let id = Id::unique(("title", i));
                let r = w::cell_field(&mut ui, cell(cols.title), id, &format!("Title of track {n}"), &mut self.titles[i], framed);
                if focus_title && selected {
                    r.request_focus();
                    r.scroll_to_me(None);
                }
                if r.gained_focus() {
                    select = Some(i);
                }
                // A title typed here becomes one history step when the field is left.
                if r.lost_focus() {
                    title_edited = Some(i);
                }

                let start_by_hand = match i.checked_sub(1) {
                    None => self.side_start != self.detected_start,
                    Some(cut) => self.cuts.get(cut).is_some_and(|c| c.manual),
                };
                let end_by_hand = self.end_overrides.contains_key(&i);
                for (col, t, what, typed) in [(cols.start, s, "Start", &mut typed_start), (cols.end, e, "End", &mut typed_end)] {
                    let tip = match what {
                        "Start" if start_by_hand => "Set by hand",
                        "End" if end_by_hand => "Set by hand",
                        "Start" => "Start, as m:ss.cc or seconds",
                        _ => "End, as m:ss.cc or seconds",
                    };
                    let id = Id::unique(("table_time", i, what));
                    let (r, v) = w::cell_time(&mut ui, cell(col), id, &format!("{what} of track {n}"), &fmt_time(t), framed, tip);
                    if r.gained_focus() {
                        select = Some(i);
                    }
                    if let Some(v) = v {
                        *typed = Some((i, v));
                    }
                }
                w::cell_text(&ui, cell(cols.length), &fmt_time(e - s), true, selected, false);

                if let Some(sure) = self.unsure_start(i) {
                    let tip = format!("Unclear pause, {:.0} % sure", sure * 100.0);
                    let name = format!("Check start of track {n}");
                    if w::check_mark(&mut ui, cell(cols.check), "Check start", &name, &tip, cols.icon_only).clicked() {
                        check = Some((i, s));
                    }
                }
            }
        });
        // The bar widens under the pointer and then reaches past the gutter.
        let beside_bar = width.min(out.inner_rect.width() - ui.spacing().scroll.bar_width);
        let filled = out.inner_rect.height().min(out.content_size.y);
        self.table_view.rows = Some(Rect::from_min_size(out.inner_rect.min, Vec2::new(beside_bar, filled)));
        self.table_view.shown = shown;
        self.table_view.height = rows;
        if !held {
            self.table_view.offset = out.state.unclamped_offset().y;
        }

        // What was typed first: the actions can move the rows it belongs to.
        if let Some((i, t)) = typed_start {
            self.type_start(i, &t);
        }
        if let Some((i, t)) = typed_end {
            self.type_end(i, &t);
        }
        if let Some(i) = title_edited {
            self.record(format!("Title of track {:02} changed", i + 1));
        }
        if let Some(i) = select {
            self.select_track(Some(i), true);
        }
        if let Some((i, s)) = check {
            self.select_track(Some(i), true);
            self.show_range(s - 6.0, s + 6.0);
        }
        if let Some((s, e)) = zoom {
            self.show_track(s, e);
        }
        if let Some(action) = action {
            self.act_on_track(action);
        }
    }

    /// The title bar. Every button acts on the selected track.
    fn track_actions(&self, ui: &mut Ui, slices: &[(f64, f64)]) -> Option<Action> {
        let selected = self.selected.and_then(|i| slices.get(i).map(|r| (i, *r)));
        let none = selected.is_none().then_some("Select a track first");
        let later = none.or(selected.is_some_and(|(i, _)| i == 0).then_some("Select a later track first"));
        let at = self.player.position();
        let inside = selected.is_some_and(|(_, (s, e))| at > s + 0.2 && at < e - 0.2);
        let split = none.or((!inside).then_some("Put the playhead inside this track first"));
        let mut action = None;
        w::toolbar(ui, "Tracks", |ui| {
            for (icon, name, tip, why, what) in [
                (icons::PLAY, "Play track", "Play track, from its start", none, Action::Play),
                (icons::LISTEN, "Play transition", "Play transition, 4 s before to 4 s after the start", later, Action::Transition),
                (icons::FRAME, "Show track", "Show track in the waveform", none, Action::Show),
            ] {
                if w::icon_button(ui, icon, name, tip, why).clicked() {
                    action = Some(what);
                }
            }
            // What corrects a cut is named in words, as long as there is room.
            let fixes = [
                (icons::ARROWS_SPLIT, "Split at playhead", "Split at playhead (M)", split, Action::Split),
                (icons::JOIN, "Join with previous", "Join with previous (Delete)", later, Action::Join),
            ];
            let wanted: f32 = fixes.iter().map(|f| w::button_width(ui, f.1) + space::S).sum();
            let words = ui.available_width() >= wanted;
            for (icon, name, tip, why, what) in fixes {
                let r = if words {
                    ui.add_space(space::S - space::XS);
                    w::button(ui, Kind::Secondary, name, tip, why)
                } else {
                    w::icon_button(ui, icon, name, tip, why)
                };
                if r.clicked() {
                    action = Some(what);
                }
            }
        });
        action
    }

    fn act_on_track(&mut self, action: Action) {
        let Some(i) = self.selected else { return };
        let Some((s, e)) = self.slices().get(i).copied() else { return };
        match action {
            Action::Play => self.player.play_range(s, None),
            Action::Transition => self.player.play_range(s - 4.0, Some(s + 4.0)),
            Action::Show => self.show_track(s, e),
            Action::Split => self.add_cut(self.player.position()),
            Action::Join => self.join_with_previous(i),
        }
    }

    /// Fits the track from `s` to `e` into the waveform, with a little around it.
    fn show_track(&mut self, s: f64, e: f64) {
        let pad = ((e - s) * 0.04).max(0.5);
        self.show_range(s - pad, e + pad);
    }
}
