//! The shared controls, one per job (docs/DESIGN.md, "Controls"). Feature panels compose
//! these and never style a widget of their own.
//!
//! `why` disables a control and becomes its tooltip. Under test every control checks
//! that its tooltip is short enough.

use std::sync::Arc;

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Id, Key, Label, Layout, Margin, Painter, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, TextEdit, Ui, UiBuilder, UiStackInfo, Vec2, WidgetInfo,
};

use super::icons;
use super::theme::{self, color, metric, space};

/// The longest tooltip or panel note, in characters.
#[cfg(test)]
const LIMIT: usize = 60;
/// How far outside its control the focus ring sits.
const RING: f32 = 2.0;
const RING_W: f32 = 1.5;

/// Names the text that breaks the limit; checked in every test that draws the control.
#[cfg_attr(not(test), allow(unused_variables))]
fn limit(what: &str, text: &str) {
    #[cfg(test)]
    assert!(text.chars().count() <= LIMIT, "{what} longer than {LIMIT} characters: {text:?}");
}

/// The tooltip of a control: `why` while it is disabled, else `tip`, in the small style.
fn tooltip(r: Response, tip: &str, why: Option<&str>) -> Response {
    limit("tooltip", tip);
    let small = |t: &str| RichText::new(t).font(theme::small());
    match why {
        Some(why) => {
            limit("tooltip", why);
            r.on_disabled_hover_text(small(why))
        }
        None if tip.is_empty() => r,
        // Disabled by the surrounding `Ui`, a control still says what it does.
        None => r.on_hover_text(small(tip)).on_disabled_hover_text(small(tip)),
    }
}

/// A tooltip at the pointer, for a drawn area whose parts each say something else.
pub fn pointer_tip(r: Response, tip: &str) -> Response {
    limit("tooltip", tip);
    r.on_hover_text_at_pointer(RichText::new(tip).font(theme::small()))
}

/// The painter for a shared control: at full strength also when disabled, because the
/// disabled state has its own color.
fn painter(ui: &Ui) -> Painter {
    let mut p = ui.painter().clone();
    p.set_opacity(1.0);
    p
}

/// Whether a control shows as hovered (or pressed) and as focused.
fn look(r: &Response) -> (bool, bool) {
    (r.enabled() && (r.hovered() || r.is_pointer_button_down_on()), r.has_focus())
}

fn corner(radius: u8) -> CornerRadius {
    CornerRadius::same(radius)
}

fn last_focus() -> Id {
    Id::unique("last_focus")
}

/// Notes at the end of a frame what has the focus.
pub fn remember_focus(ctx: &egui::Context) {
    let focused = ctx.memory(|m| m.focused());
    ctx.data_mut(|d| d.insert_temp(last_focus(), focused));
}

/// The focus ring around `rect`. It may reach a little outside the clip rectangle, so
/// that a control flush with a scroll area or panel edge keeps its ring in the margin.
pub fn ring(ui: &Ui, rect: Rect) {
    // What has just been reached is scrolled into view.
    let focused = ui.memory(|m| m.focused());
    if ui.data(|d| d.get_temp::<Option<Id>>(last_focus())) != Some(focused) {
        ui.scroll_to_rect(rect.expand(RING + RING_W), None);
    }
    paint_ring(ui, rect);
}

/// The same without a scroll, for what fills its scroll area.
fn paint_ring(ui: &Ui, rect: Rect) {
    let mut p = painter(ui);
    p.set_clip_rect(ui.clip_rect().expand(RING + RING_W + 0.5));
    p.rect_stroke(rect.expand(RING), corner(metric::RADIUS + RING as u8), Stroke::new(RING_W, color::FOCUS), StrokeKind::Outside);
}

/// Adds what `add` draws as a control that is disabled when there is a `why`.
fn gated(ui: &mut Ui, why: Option<&str>, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    ui.add_enabled(why.is_none(), add)
}

fn describe(r: &Response, role: egui::Role, name: &str, selected: Option<bool>) {
    let enabled = r.enabled();
    r.widget_info(|| {
        let mut info = WidgetInfo::labeled(role, enabled, name);
        info.selected = selected;
        info
    });
}

/// How much a button calls for attention.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The blue fill; at most one per panel or dialog (Save is separate).
    Primary,
    /// Gray fill.
    Secondary,
    /// No fill until hovered.
    Quiet,
}

/// How wide `button` draws `text`.
pub fn button_width(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), theme::heading(), Color32::PLACEHOLDER).size().x + 2.0 * space::M
}

/// The buttons of a dialog, each (kind, text, tooltip, why it is off). They are given
/// from left to right, which is the order of Tab, in a row that is filled from the right.
pub fn button_row(ui: &mut Ui, buttons: &[(Kind, &str, &str, Option<&str>)]) -> Vec<Response> {
    let gaps = ui.spacing().item_spacing.x * buttons.len().saturating_sub(1) as f32;
    let width = buttons.iter().map(|b| button_width(ui, b.1)).sum::<f32>() + gaps;
    ui.allocate_ui_with_layout(Vec2::new(width, metric::BUTTON_L), Layout::left_to_right(Align::Center), |ui| {
        buttons.iter().map(|&(kind, text, tip, why)| button(ui, kind, text, tip, why)).collect()
    })
    .inner
}

fn text_button(ui: &mut Ui, kind: Kind, text: &str, tip: &str, why: Option<&str>, wide: bool) -> Response {
    let r = gated(ui, why, |ui| {
        let galley = ui.painter().layout_no_wrap(text.to_owned(), theme::heading(), Color32::PLACEHOLDER);
        let height = if wide || kind == Kind::Primary { metric::BUTTON_L } else { metric::BUTTON_H };
        let width = if wide { ui.available_width() } else { galley.size().x + 2.0 * space::M };
        let (rect, r) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        describe(&r, egui::Role::Button, text, None);
        let (hovered, focused) = look(&r);
        let (fill, ink) = match (kind, r.enabled()) {
            (Kind::Primary, true) => (Some(if hovered { color::PRIMARY_HOVER } else { color::PRIMARY }), color::ON_PRIMARY),
            (Kind::Secondary, true) => (Some(if hovered { color::HOVER } else { color::BUTTON }), color::TEXT),
            (Kind::Quiet, true) => (hovered.then_some(color::HOVER), color::TEXT),
            (Kind::Quiet, false) => (None, color::OFF),
            (_, false) => (Some(color::BUTTON), color::OFF),
        };
        let p = painter(ui);
        if let Some(fill) = fill {
            p.rect_filled(rect, corner(metric::RADIUS), fill);
        }
        p.galley(rect.center() - galley.size() / 2.0, galley, ink);
        if focused {
            ring(ui, rect);
        }
        r
    });
    tooltip(r, tip, why)
}

/// A text button.
pub fn button(ui: &mut Ui, kind: Kind, text: &str, tip: &str, why: Option<&str>) -> Response {
    text_button(ui, kind, text, tip, why, false)
}

/// A text button over the whole width (the end of a panel or form).
pub fn button_wide(ui: &mut Ui, kind: Kind, text: &str, tip: &str, why: Option<&str>) -> Response {
    text_button(ui, kind, text, tip, why, true)
}

/// Marks the icons of a panel header, which are smaller than those of the bars.
const PANEL_ICONS: &str = "panel-icons";

/// What the dot on an icon button stands for. The button's name says it in words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dot {
    /// Something is missing.
    Bad,
    /// Something was changed, or there is news.
    Changed,
}

fn paint_dot(p: &Painter, rect: Rect, dot: Dot) {
    let ink = match dot {
        Dot::Bad => color::BAD,
        Dot::Changed => color::FOCUS,
    };
    p.circle_filled(rect.right_top() + Vec2::new(-7.0, 7.0), 3.5, ink);
}

fn square_button(ui: &mut Ui, icon: &str, name: &str, on: Option<bool>) -> Response {
    let in_panel = ui.stack().iter().any(|s| s.tags().contains(PANEL_ICONS));
    let size = if in_panel { metric::ICON } else { metric::ICON_BAR };
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(metric::BUTTON_L), Sense::click());
    describe(&r, egui::Role::Button, name, on);
    let (hovered, focused) = look(&r);
    let ink = match (r.enabled(), hovered || on == Some(true)) {
        (false, _) => color::OFF,
        (true, true) => color::TEXT,
        (true, false) => color::LABEL,
    };
    let p = painter(ui);
    if hovered || on == Some(true) {
        p.rect_filled(rect, corner(metric::RADIUS), color::HOVER);
    }
    // The fill alone is also what hovering shows: what is on has the edge of a selected tile.
    if on == Some(true) {
        let edge = if r.enabled() { color::FOCUS } else { color::OFF };
        p.rect_stroke(rect, corner(metric::RADIUS), Stroke::new(RING_W, edge), StrokeKind::Inside);
    }
    p.text(rect.center(), egui::Align2::CENTER_CENTER, icon, theme::icon(size), ink);
    if focused {
        ring(ui, rect);
    }
    r
}

/// An icon without text. `name` is its accessible name; `tip` starts with it.
pub fn icon_button(ui: &mut Ui, icon: &str, name: &str, tip: &str, why: Option<&str>) -> Response {
    let r = gated(ui, why, |ui| square_button(ui, icon, name, None));
    tooltip(r, tip, why)
}

/// An icon button with a dot; `name` includes what the dot says and is the tooltip too.
pub fn dot_button(ui: &mut Ui, icon: &str, name: &str, dot: Option<Dot>, why: Option<&str>) -> Response {
    let r = gated(ui, why, |ui| {
        let r = square_button(ui, icon, name, None);
        if let Some(dot) = dot {
            paint_dot(&painter(ui), r.rect, dot);
        }
        r
    });
    tooltip(r, name, why)
}

/// A tool of the strip, selected while its panel is open. `name` is the tooltip too.
pub fn strip_button(ui: &mut Ui, icon: &str, name: &str, on: bool, dot: Option<Dot>, why: Option<&str>) -> Response {
    let r = gated(ui, why, |ui| {
        let (rect, r) = ui.allocate_exact_size(Vec2::splat(metric::STRIP_ICON), Sense::click());
        describe(&r, egui::Role::Button, name, Some(on));
        let (hovered, focused) = look(&r);
        let ink = match (r.enabled(), hovered || on) {
            (false, _) => color::OFF,
            (true, true) => color::TEXT,
            (true, false) => color::LABEL,
        };
        let p = painter(ui);
        // No blue edge: that is for the selection and the focus. Hovering is fainter than open.
        if on || hovered {
            p.rect_filled(rect, corner(metric::RADIUS), if on { color::HOVER } else { color::BUTTON });
        }
        p.text(rect.center(), egui::Align2::CENTER_CENTER, icon, theme::icon(metric::ICON_STRIP), ink);
        if let Some(dot) = dot {
            paint_dot(&p, rect, dot);
        }
        if focused {
            ring(ui, rect);
        }
        r
    });
    tooltip(r, name, why)
}

/// The width of the arrow of `save_button`.
const ARROW_W: f32 = 24.0;

/// How wide `save_button` draws.
pub fn save_button_width(ui: &Ui, text: &str) -> f32 {
    button_width(ui, text) + 1.0 + ARROW_W
}

/// Save and, beside it, the arrow that picks what it writes, each with its own reason
/// to be off. Returns both.
pub fn save_button(ui: &mut Ui, text: &str, name: &str, due: bool, tip: &str, arrow: &str, why: Option<&str>, arrow_why: Option<&str>) -> (Response, Response) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), theme::heading(), Color32::PLACEHOLDER);
    let main_w = galley.size().x + 2.0 * space::M;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(main_w + 1.0 + ARROW_W, metric::BUTTON_L), Sense::hover());
    let main = Rect::from_min_size(rect.min, Vec2::new(main_w, rect.height()));
    let side = Rect::from_min_max(egui::pos2(main.right() + 1.0, rect.top()), rect.max);
    let part = |ui: &mut Ui, at: Rect, name: &str, radius: CornerRadius, why: Option<&str>| {
        let enabled = ui.is_enabled() && why.is_none();
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let mut r = ui.interact(at, ui.scope_id().with(("save", name)), sense);
        // Without this a disabled part shows no reason.
        r.flags.set(egui::response::Flags::ENABLED, enabled);
        r.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, name));
        let (hovered, focused) = look(&r);
        let (fill, ink) = match (enabled, hovered) {
            (false, _) => (color::BUTTON, color::OFF),
            (true, false) if due => (color::PRIMARY, color::ON_PRIMARY),
            (true, true) if due => (color::PRIMARY_HOVER, color::ON_PRIMARY),
            (true, false) => (color::BUTTON, color::TEXT),
            (true, true) => (color::HOVER, color::TEXT),
        };
        painter(ui).rect_filled(at, radius, fill);
        if focused {
            ring(ui, at);
        }
        (r, ink)
    };
    let n = metric::RADIUS;
    let (main_r, main_ink) = part(ui, main, name, CornerRadius { nw: n, sw: n, ne: 0, se: 0 }, why);
    let (side_r, side_ink) = part(ui, side, arrow, CornerRadius { nw: 0, sw: 0, ne: n, se: n }, arrow_why);
    let p = painter(ui);
    p.galley(main.center() - galley.size() / 2.0, galley, main_ink);
    p.text(side.center(), egui::Align2::CENTER_CENTER, icons::CHEVRON_DOWN, theme::icon(metric::ICON), side_ink);
    (tooltip(main_r, tip, why), tooltip(side_r, arrow, arrow_why))
}

/// The fewest characters of a cut name that still say something.
const NAME_CHARS: usize = 8;

/// The room `side_name` needs to show `name`: all of it, or its first characters.
pub fn side_name_room(ui: &Ui, name: &str) -> f32 {
    let width = |t: &str| ui.painter().layout_no_wrap(t.to_owned(), theme::heading(), Color32::PLACEHOLDER).size().x;
    let head: String = name.chars().take(NAME_CHARS).chain(['…']).collect();
    width(name).min(width(&head)).ceil()
}

/// The name of the opened side in the room that is left, the full one as tooltip. Where
/// too little of it would show, it is left out and its place keeps the tooltip.
pub fn side_name(ui: &mut Ui, name: &str) {
    let room = ui.available_width();
    let r = if room >= side_name_room(ui, name) {
        let text = RichText::new(name).font(theme::heading()).color(color::TEXT);
        ui.add(Label::new(text).truncate().show_tooltip_when_elided(false))
    } else {
        let (_, r) = ui.allocate_exact_size(Vec2::new(room.max(0.0), metric::BUTTON_H), Sense::hover());
        r.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, name));
        r
    };
    r.on_hover_text(RichText::new(name).font(theme::small()));
}

/// How wide `time_display` draws its times, the one below the other.
pub fn stacked_time_width(ui: &Ui, position: &str, length: &str) -> f32 {
    text_width(ui, position).max(text_width(ui, &format!("/ {length}")))
}

/// The playhead and, dimmed, the length behind it, centered in `width`; in a width too
/// small for one line the length goes below.
pub fn time_display(ui: &mut Ui, position: &str, length: &str, width: f32) {
    let layout = |ui: &Ui, text: String| ui.painter().layout_no_wrap(text, theme::body(), Color32::PLACEHOLDER);
    let (a, mut b) = (layout(ui, position.to_owned()), layout(ui, format!(" / {length}")));
    let stacked = width < a.size().x + b.size().x;
    if stacked {
        b = layout(ui, format!("/ {length}"));
    }
    let all = if stacked { a.size().x.max(b.size().x) } else { a.size().x + b.size().x };
    let height = if stacked { metric::BUTTON_L } else { metric::BUTTON_H };
    let (rect, r) = ui.allocate_exact_size(Vec2::new(width.max(all), height), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, format!("{position} / {length}")));
    let (at, second) = if stacked {
        let x = |w: f32| rect.center().x - w / 2.0;
        (egui::pos2(x(a.size().x), rect.center().y - a.size().y), egui::pos2(x(b.size().x), rect.center().y))
    } else {
        let at = egui::pos2(rect.center().x - all / 2.0, rect.center().y - a.size().y / 2.0);
        (at, at + Vec2::new(a.size().x, 0.0))
    };
    let p = painter(ui);
    p.galley(at, a, color::TEXT);
    p.galley(second, b, color::DIM);
    tooltip(r, "Playhead and length of the recording", None);
}

/// How wide `footer_text` draws `text`.
pub fn footer_width(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), theme::small(), Color32::PLACEHOLDER).size().x
}

/// A state shown in the footer.
pub fn footer_text(ui: &mut Ui, text: &str) -> Response {
    ui.add(Label::new(RichText::new(text).font(theme::small()).color(color::DIM)).extend())
}

/// The same in a field of fixed width, so that nothing moves when it changes.
pub fn footer_value(ui: &mut Ui, text: &str, width: f32) {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(width, metric::BUTTON_H), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, text));
    painter(ui).text(rect.center(), egui::Align2::CENTER_CENTER, text, theme::small(), color::DIM);
}

/// The output level of the two channels over a scale from `floor` to 0 dB, `OK` below
/// -12, `WARN` from there and `BAD` from -3, with the louder value beside it.
pub fn meter(ui: &mut Ui, db: [f32; 2], floor: f32, width: f32) {
    const VALUE_W: f32 = 48.0;
    const BAR_H: f32 = 5.0;
    let peak = db[0].max(db[1]);
    let value = if peak > floor { format!("{:.0} dB", peak).replace('-', "\u{2212}") } else { "\u{2013}".into() };
    let (rect, r) = ui.allocate_exact_size(Vec2::new(width + VALUE_W, metric::BUTTON_L), Sense::hover());
    r.widget_info(|| {
        let mut info = WidgetInfo::labeled(egui::Role::ProgressIndicator, true, "Output level");
        info.current_text_value = Some(value.clone());
        info
    });
    let x = |db: f32| rect.left() + ((db - floor) / -floor).clamp(0.0, 1.0) * width;
    let p = painter(ui);
    for (channel, level) in db.into_iter().enumerate() {
        let top = rect.top() + 3.0 + channel as f32 * (BAR_H + 1.0);
        let row = |from: f32, to: f32| Rect::from_min_max(egui::pos2(x(from), top), egui::pos2(x(to), top + BAR_H));
        p.rect_filled(row(floor, 0.0), 0.0, color::FIELD);
        for (from, to, ink) in [(floor, -12.0, color::OK), (-12.0, -3.0, color::WARN), (-3.0, 0.0, color::BAD)] {
            if level > from {
                p.rect_filled(row(from, level.min(to)), 0.0, ink);
            }
        }
    }
    // The scale: a label that would run into the one before is left out.
    let y = rect.top() + 15.0;
    let mut free = rect.left();
    for mark in [floor, -24.0, -12.0, 0.0] {
        let galley = p.layout_no_wrap(format!("{mark:.0}").replace('-', "\u{2212}"), theme::small(), color::DIM);
        let left = (x(mark) - galley.size().x / 2.0).clamp(rect.left(), rect.left() + width - galley.size().x);
        p.line_segment([egui::pos2(x(mark), y), egui::pos2(x(mark), y + 2.0)], Stroke::new(1.0, color::TRACK));
        if left >= free {
            free = left + galley.size().x + space::XS;
            p.galley(egui::pos2(left, y + 2.0), galley, color::DIM);
        }
    }
    let at = egui::pos2(rect.right(), rect.center().y);
    p.text(at, egui::Align2::RIGHT_CENTER, value, theme::small(), color::DIM);
}

/// The clip indicator: lit until clicked.
pub fn clip_light(ui: &mut Ui, clipped: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(34.0, 24.0), Sense::click());
    describe(&r, egui::Role::Button, if clipped { "Clip, clipped" } else { "Clip" }, None);
    let (hovered, focused) = look(&r);
    let p = painter(ui);
    let ink = if clipped {
        p.rect_filled(rect, corner(metric::RADIUS), color::BAD);
        color::CANVAS
    } else {
        if hovered {
            p.rect_filled(rect, corner(metric::RADIUS), color::HOVER);
        }
        color::DIM
    };
    p.text(rect.center(), egui::Align2::CENTER_CENTER, "Clip", theme::small(), ink);
    if focused {
        ring(ui, rect);
    }
    tooltip(r, if clipped { "Clip, click to clear" } else { "Clip, lights up at full scale" }, None)
}

/// The slider from the waveform (0) to the spectrum (1); double-click for the middle.
pub fn mix_slider(ui: &mut Ui, mix: &mut f32, width: f32) -> Response {
    let before = *mix;
    let mut r = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = width;
            ui.add(egui::Slider::new(mix, 0.0..=1.0).show_value(false).trailing_fill(false))
        })
        .inner;
    // Where a drag began, for Esc to go back to.
    let key = r.id.with("before");
    if !ui.input(|i| i.pointer.any_down()) {
        ui.data_mut(|d| d.remove::<f32>(key));
    } else if ui.input(|i| i.key_pressed(Key::Escape)) {
        if let Some(start) = ui.data(|d| d.get_temp::<f32>(key)) {
            *mix = start;
            r.mark_changed();
        }
    } else if r.is_pointer_button_down_on() {
        ui.data_mut(|d| {
            d.get_temp_mut_or(key, before);
        });
    }
    ui.ctx().accesskit_node_builder(r.id, |node| node.set_label("Wave to Spectrum"));
    if r.has_focus() {
        ring(ui, r.rect);
    }
    let mut r = tooltip(r, "Wave to Spectrum, double-click for both", None);
    if r.double_clicked() {
        *mix = 0.5;
        r.mark_changed();
    }
    r
}

/// A dialog with a title, its content and a row of buttons, which `buttons` adds from the
/// right. True beside what they return when Esc or a click outside asks to leave it.
pub fn modal<R>(ctx: &egui::Context, title: &str, body: impl FnOnce(&mut Ui), buttons: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    modal_of(ctx, metric::DIALOG_W, title, body, buttons)
}

/// A dialog to read a long `text` in, with the button `Close`. True when it is to close.
/// The text has the focus when `focus` is set: then the arrow keys scroll it.
pub fn text_modal(ctx: &egui::Context, title: &str, text: &str, focus: bool) -> bool {
    let body = |ui: &mut Ui| {
        let r = long_text(ui, title, text);
        if focus {
            r.request_focus();
        }
    };
    let close = |ui: &mut Ui| button(ui, Kind::Secondary, "Close", "", None).clicked();
    let (closed, left) = modal_of(ctx, metric::DIALOG_TEXT_W, title, body, close);
    closed || left
}

/// A text of thousands of lines in a scroll area. It draws only the lines in view.
fn long_text(ui: &mut Ui, name: &str, text: &str) -> Response {
    let width = ui.available_width();
    let font = theme::small();
    let line_h = ui.fonts_mut(|f| f.row_height(&font)) + 2.0;
    // The lines are broken once for each width.
    let key = ui.scope_id().with(("long_text", name, width.to_bits(), ui.pixels_per_point().to_bits()));
    let lines = ui.data(|d| d.get_temp::<Arc<Vec<String>>>(key)).unwrap_or_else(|| {
        let broken = |line: &str| {
            let galley = ui.painter().layout(line.to_owned(), font.clone(), Color32::PLACEHOLDER, width);
            galley.rows.iter().map(|r| r.text().trim_end().to_owned()).collect::<Vec<_>>()
        };
        let lines = Arc::new(text.lines().flat_map(broken).collect::<Vec<_>>());
        ui.data_mut(|d| d.insert_temp(key, lines.clone()));
        lines
    });
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, line_h * lines.len() as f32), Sense::hover());
    let r = ui.interact(rect, ui.scope_id().with(("long_text", name)), Sense::focusable_noninteractive());
    r.widget_info(|| {
        let mut info = WidgetInfo::labeled(egui::Role::Label, true, name);
        info.current_text_value = Some(text.to_owned());
        info
    });
    let seen = rect.intersect(ui.clip_rect());
    let first = ((seen.top() - rect.top()) / line_h).max(0.0) as usize;
    let last = ((seen.bottom() - rect.top()) / line_h).ceil().max(0.0) as usize;
    for (i, line) in lines.iter().enumerate().take(last).skip(first) {
        let at = egui::pos2(rect.left(), rect.top() + i as f32 * line_h);
        ui.painter().text(at, egui::Align2::LEFT_TOP, line, font.clone(), color::LABEL);
    }
    if r.has_focus() {
        let filter = egui::EventFilter { vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, filter));
        let page = seen.height() - line_h;
        let keys = [
            (Key::ArrowDown, -3.0 * line_h), (Key::ArrowUp, 3.0 * line_h), (Key::PageDown, -page), (Key::PageUp, page),
            (Key::End, -rect.height()), (Key::Home, rect.height()),
        ];
        for (key, by) in keys {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                ui.scroll_with_delta_animation(Vec2::new(0.0, by), egui::style::ScrollAnimation::none());
            }
        }
        paint_ring(ui, seen);
    }
    r
}

fn modal_of<R>(ctx: &egui::Context, width: f32, title: &str, body: impl FnOnce(&mut Ui), buttons: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    let screen = ctx.content_rect().size();
    let modal = egui::Modal::new(Id::unique(("dialog", title))).frame(theme::dialog()).show(ctx, |ui| {
        ui.set_width(width.min(screen.x - 4.0 * space::XL));
        ui.add(Label::new(RichText::new(title).font(theme::title()).color(color::TEXT)));
        let room = (screen.y - 160.0).max(120.0);
        // Up to `room` at once: an area only offers the height it had the frame before.
        // A body that overflows gives its scrollbar room of its own.
        ui.spacing_mut().scroll.floating_allocated_width = space::S;
        egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).show(ui, body);
        // As high as the primary button, so that every button is centered on one line.
        let row = Vec2::new(ui.available_width(), metric::BUTTON_L);
        ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), buttons).inner
    });
    let left = modal.should_close();
    (modal.inner, left)
}

/// An on/off icon of a bar or panel header; `name` is its accessible name, `tip` starts with it.
pub fn icon_toggle(ui: &mut Ui, on: &mut bool, icon: &str, name: &str, tip: &str, why: Option<&str>) -> Response {
    let mut r = gated(ui, why, |ui| square_button(ui, icon, name, Some(*on)));
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    tooltip(r, tip, why)
}

/// One of a few tools an icon explains: the icon over its label. In a row the tiles
/// have one width; otherwise a tile fills its column.
pub fn tile(ui: &mut Ui, icon: &str, text: &str, tip: &str, on: bool) -> Response {
    let width = if ui.layout().is_horizontal() { 72.0 } else { ui.available_width() };
    let (rect, r) = ui.allocate_exact_size(Vec2::new(width, metric::TILE_H), Sense::click());
    describe(&r, egui::Role::Button, text, Some(on));
    let (hovered, focused) = look(&r);
    let enabled = r.enabled();
    let ink = |c: Color32| if enabled { c } else { color::OFF };
    let p = painter(ui);
    p.rect_filled(rect, corner(metric::RADIUS), if on || hovered { color::HOVER } else { color::FIELD });
    if on {
        p.rect_stroke(rect, corner(metric::RADIUS), Stroke::new(RING_W, color::FOCUS), StrokeKind::Inside);
    }
    let x = rect.center().x;
    p.text(egui::pos2(x, rect.top() + 19.0), egui::Align2::CENTER_CENTER, icon, theme::icon(metric::ICON), ink(color::TEXT));
    let under = if on || hovered { color::TEXT } else { color::LABEL };
    p.text(egui::pos2(x, rect.bottom() - 14.0), egui::Align2::CENTER_CENTER, text, theme::small(), ink(under));
    if focused {
        ring(ui, rect);
    }
    tooltip(r, tip, None)
}

/// On or off, with its label.
pub fn checkbox(ui: &mut Ui, on: &mut bool, text: &str, tip: &str, why: Option<&str>) -> Response {
    const BOX: f32 = 16.0;
    let mut r = gated(ui, why, |ui| {
        let left = BOX + space::S;
        let room = if ui.layout().is_horizontal() { f32::INFINITY } else { (ui.available_width() - left).max(40.0) };
        let galley = ui.painter().layout(text.to_owned(), theme::body(), Color32::PLACEHOLDER, room);
        let size = Vec2::new(left + galley.size().x, galley.size().y.max(metric::BUTTON_H));
        let (rect, r) = ui.allocate_exact_size(size, Sense::click());
        let (hovered, focused) = look(&r);
        let enabled = r.enabled();
        let mark = Rect::from_center_size(egui::pos2(rect.left() + BOX / 2.0, rect.center().y), Vec2::splat(BOX));
        let p = painter(ui);
        let fill = match (*on != r.clicked(), enabled, hovered) {
            (true, true, false) => color::ACCENT,
            (true, true, true) => color::ACCENT_HOVER,
            (true, false, _) => color::OFF,
            (false, _, true) => color::HOVER,
            (false, _, false) => color::FIELD,
        };
        p.rect_filled(mark, corner(metric::RADIUS / 2), fill);
        if *on != r.clicked() {
            p.text(mark.center(), egui::Align2::CENTER_CENTER, icons::CHECK, theme::icon(BOX - 3.0), color::CANVAS);
        } else {
            let edge = if enabled { color::TRACK } else { color::OFF };
            p.rect_stroke(mark, corner(metric::RADIUS / 2), Stroke::new(1.0, edge), StrokeKind::Inside);
        }
        let ink = if enabled { color::TEXT } else { color::OFF };
        p.galley(egui::pos2(rect.left() + left, rect.center().y - galley.size().y / 2.0), galley, ink);
        if focused {
            ring(ui, rect);
        }
        r
    });
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    describe(&r, egui::Role::CheckBox, text, Some(*on));
    tooltip(r, tip, why)
}

/// One choice out of two to four, side by side over the whole width, under `label` if
/// there is one. Each option is (value, name, tooltip). True when the value changed.
pub fn segmented<T: PartialEq + Clone>(ui: &mut Ui, label: &str, value: &mut T, options: &[(T, &str, &str)]) -> bool {
    segmented_gated(ui, label, value, options, None)
}

/// `segmented` with one option that cannot be chosen, and why.
pub fn segmented_gated<T: PartialEq + Clone>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    options: &[(T, &str, &str)],
    off: Option<(T, &str)>,
) -> bool {
    const PAD: f32 = 2.0;
    let mut changed = false;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = space::XS;
        if !label.is_empty() {
            ui.add(Label::new(RichText::new(label).color(if ui.is_enabled() { color::LABEL } else { color::OFF })));
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), metric::BUTTON_H), Sense::hover());
        painter(ui).rect_filled(rect, corner(metric::RADIUS), color::FIELD);
        let n = options.len().max(1) as f32;
        let w = (rect.width() - PAD * (n + 1.0)) / n;
        let mut focused_at = None;
        for (i, (v, name, tip)) in options.iter().enumerate() {
            let min = egui::pos2(rect.left() + PAD + i as f32 * (w + PAD), rect.top() + PAD);
            let cell = Rect::from_min_size(min, Vec2::new(w, rect.height() - 2.0 * PAD));
            let why = off.as_ref().filter(|o| o.0 == *v).map(|o| o.1);
            let id = ui.scope_id().with(("segment", label, i));
            let r = ui.add_enabled_ui(why.is_none(), |ui| ui.interact(cell, id, Sense::click())).inner;
            if r.clicked() && *value != *v {
                *value = v.clone();
                changed = true;
            }
            let selected = *value == *v;
            describe(&r, egui::Role::Button, name, Some(selected));
            let (hovered, focused) = look(&r);
            let p = painter(ui);
            if selected || hovered {
                p.rect_filled(cell, corner(metric::RADIUS - 1), if selected { color::HOVER } else { color::BUTTON });
            }
            let ink = match (r.enabled(), selected || hovered) {
                (false, _) => color::OFF,
                (true, true) => color::TEXT,
                (true, false) => color::LABEL,
            };
            p.text(cell.center(), egui::Align2::CENTER_CENTER, name, theme::heading(), ink);
            if focused {
                focused_at = Some(cell);
            }
            tooltip(r, tip, why);
        }
        // Over all segments, so that no neighbor covers it.
        if let Some(cell) = focused_at {
            ring(ui, cell);
        }
    });
    changed
}

/// How a slider's values are spread along its rail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale {
    Linear,
    /// For times heard in ratios; `min` above zero.
    Log,
    /// More room for small values, from a `min` that may be zero.
    Square,
}

/// What one slider is, apart from its value.
#[derive(Clone, Copy)]
pub struct SliderSpec {
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: f64,
    pub scale: Scale,
    /// The value with its unit, as shown and as read back from typing.
    pub show: fn(f64) -> String,
    pub tip: &'static str,
}

/// What a slider did in this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slid {
    /// A new gesture changed the value for the first time: its undo step starts here,
    /// also when the one before never finished.
    pub began: bool,
    /// The value changed.
    pub changed: bool,
    /// A drag, key press, typed value or double-click has ended with another value than
    /// it began with: the moment for one undo step.
    pub finished: bool,
}

impl SliderSpec {
    fn share(&self, value: f64) -> f64 {
        let linear = ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0);
        match self.scale {
            Scale::Log if self.min > 0.0 => ((value / self.min).ln() / (self.max / self.min).ln()).clamp(0.0, 1.0),
            Scale::Square => linear.sqrt(),
            _ => linear,
        }
    }

    fn at(&self, share: f64) -> f64 {
        let t = share.clamp(0.0, 1.0);
        self.snap(match self.scale {
            Scale::Log if self.min > 0.0 => self.min * (self.max / self.min).powf(t),
            Scale::Square => self.min + t * t * (self.max - self.min),
            _ => self.min + t * (self.max - self.min),
        })
    }

    fn snap(&self, value: f64) -> f64 {
        let v = if self.step > 0.0 {
            let steps = (value / self.step).round();
            // Dividing gives 0.85, where multiplying by 0.05 gives 0.8500000000000001.
            let per_one = (1.0 / self.step).round();
            if (per_one * self.step - 1.0).abs() < 1e-9 { steps / per_one } else { steps * self.step }
        } else {
            value
        };
        v.clamp(self.min, self.max)
    }

    /// The value typed as shown, on a step: `45` is 0.45 where 0.45 reads `45 %`. None if
    /// the text is no number.
    fn typed(&self, text: &str) -> Option<f64> {
        let shown = number(&(self.show)(self.max)).filter(|v| *v != 0.0 && self.max != 0.0);
        let factor = shown.map_or(1.0, |v| 10f64.powf((v / self.max).abs().log10().round()));
        Some(self.snap(number(text)? / factor))
    }
}

/// A number with a decimal comma or period and, behind it, a unit that is ignored.
fn number(text: &str) -> Option<f64> {
    let text = text.trim().replace(',', ".").replace('\u{2212}', "-");
    let end = text.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '+' | '-'))).unwrap_or(text.len());
    let (value, unit) = text.split_at(end);
    if unit.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    value.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A gesture on a slider that changed its value and has not ended yet.
#[derive(Clone, Copy)]
struct Gesture {
    /// The value before the gesture.
    start: f64,
    /// The value the slider last left; any other one was set from outside.
    left: f64,
    /// The last frame the slider was drawn in.
    frame: u64,
    /// A click on the rail at this time may still become a double-click.
    clicked: Option<f64>,
}

/// Whether two values are one, also after a caller kept it as `f32`.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0)
}

/// The text being typed into a slider's value.
#[derive(Clone)]
struct Typing {
    text: String,
    /// The text the field opened with; unchanged, it sets nothing.
    opened: String,
    /// The field has not asked for the focus yet.
    fresh: bool,
    /// Its text is not selected yet.
    unselected: bool,
}

/// A number: label left, value right, the rail over the whole width below. Double-click
/// resets, a click on the value lets the user type, arrow keys step.
pub fn slider(ui: &mut Ui, spec: &SliderSpec, value: &mut f64, why: Option<&str>) -> Slid {
    const ROW: f32 = 24.0;
    const HANDLE: f32 = 7.0;
    let before = *value;
    let id = ui.scope_id().with(("slider", spec.label));
    let enabled = ui.is_enabled() && why.is_none();
    let (block, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0 * ROW), Sense::hover());
    let top = Rect::from_min_size(block.min, Vec2::new(block.width(), ROW));
    let rail = Rect::from_min_max(egui::pos2(block.left(), top.bottom()), block.max);
    let travel = rail.x_range().shrink(HANDLE);

    let frame = ui.ctx().cumulative_frame_nr();
    // A gesture is dropped when its value was replaced from outside (Undo, another
    // side) or the slider was not drawn: its end would belong to something else.
    let mut gesture = ui
        .data(|d| d.get_temp::<Option<Gesture>>(id))
        .flatten()
        .filter(|g| same(g.left, *value) && frame <= g.frame + 1);
    let idle = gesture.is_none();
    // Set by a change in this frame, if no gesture is under way.
    let begun = Gesture { start: before, left: before, frame, clicked: None };
    // Not through `add_enabled`: the two parts need ids that do not move with the layout.
    let mut part = ui.new_child(UiBuilder::new().id_salt(("slider", spec.label)).max_rect(block));
    if !enabled {
        part.disable();
    }
    let r = part.interact(rail, id.with("rail"), Sense::click_and_drag());

    // Esc cancels a drag, which egui then ends: the value goes back.
    if let Some(g) = gesture.as_mut().filter(|_| enabled && ui.input(|i| i.key_pressed(Key::Escape) && i.pointer.any_down())) {
        *value = g.start;
        g.clicked = None;
    }

    let mut held = false;
    if enabled {
        if r.is_pointer_button_down_on() || r.clicked() {
            if let Some(p) = r.interact_pointer_pos() {
                let v = spec.at(f64::from((p.x - travel.min) / travel.span().max(1.0)));
                if v != *value {
                    *value = v;
                    gesture.get_or_insert(begun);
                }
            }
            held = r.is_pointer_button_down_on();
        }
        if r.double_clicked() {
            if *value != spec.default {
                *value = spec.default;
                gesture.get_or_insert(begun);
            }
            if let Some(g) = &mut gesture {
                g.clicked = None;
            }
        } else if r.clicked() {
            if let Some(g) = &mut gesture {
                g.clicked = Some(ui.input(|i| i.time));
            }
        } else if r.drag_stopped() {
            if let Some(g) = &mut gesture {
                g.clicked = None;
            }
        }
        if r.has_focus() {
            // The arrows belong to the slider and do not move the focus.
            let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(r.id, filter));
            let (up, down, key_held) = ui.input(|i| {
                let up = i.num_presses(Key::ArrowRight) + i.num_presses(Key::ArrowUp);
                let down = i.num_presses(Key::ArrowLeft) + i.num_presses(Key::ArrowDown);
                let held = [Key::ArrowRight, Key::ArrowUp, Key::ArrowLeft, Key::ArrowDown].iter().any(|k| i.key_down(*k));
                (up, down, held)
            });
            if up != down {
                let v = spec.snap(*value + (up as f64 - down as f64) * spec.step);
                if v != *value {
                    *value = v;
                    gesture.get_or_insert(begun).clicked = None;
                }
            }
            held |= key_held;
        }
    }

    // The value: a button that turns into a text field.
    let shown = (spec.show)(*value);
    let galley = ui.painter().layout_no_wrap(shown.clone(), theme::body(), Color32::PLACEHOLDER);
    let value_w = (galley.size().x + space::M).max(56.0);
    let value_rect = Rect::from_min_max(egui::pos2(top.right() - value_w, top.top()), top.max);
    let edit_id = id.with("edit");
    let mut value_ring = None;
    // A press on the rail wins over what was typed.
    if r.is_pointer_button_down_on() || r.clicked() {
        ui.data_mut(|d| d.remove::<Typing>(edit_id));
    }
    let typing = ui.data(|d| d.get_temp::<Typing>(edit_id)).filter(|_| enabled);
    if let Some(mut typing) = typing {
        let mut child = part.new_child(UiBuilder::new().max_rect(value_rect).layout(Layout::left_to_right(Align::Center)));
        let edit = TextEdit::singleline(&mut typing.text).id(edit_id).desired_width(value_w).align(egui::Align2::RIGHT_CENTER);
        let field = child.add_sized(value_rect.size(), edit).labelled_by(r.id);
        if typing.fresh {
            field.request_focus();
            typing.fresh = false;
            ui.data_mut(|d| d.insert_temp(edit_id, typing));
        } else if field.has_focus() {
            if typing.unselected {
                // The whole text is selected once, so that typing replaces it. The field
                // sets its own cursor when the focus arrives, so this comes after that.
                let mut state = egui::text_edit::TextEditState::load(ui.ctx(), edit_id).unwrap_or_default();
                let end = egui::text::CCursor::new(typing.text.chars().count());
                state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
                state.store(ui.ctx(), edit_id);
                typing.unselected = false;
            }
            ui.data_mut(|d| d.insert_temp(edit_id, typing));
        } else {
            if field.lost_focus() && !ui.input(|i| i.key_pressed(Key::Escape)) && typing.text != typing.opened {
                if let Some(v) = spec.typed(&typing.text).filter(|v| *v != *value) {
                    *value = v;
                    gesture.get_or_insert(begun).clicked = None;
                }
            }
            ui.data_mut(|d| d.remove::<Typing>(edit_id));
            // The value field is gone: the keyboard goes on from its slider.
            if ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape)) {
                r.request_focus();
            }
        }
    } else {
        let v = part.interact(value_rect, id.with("value"), Sense::click());
        v.widget_info(|| {
            let mut info = WidgetInfo::labeled(egui::Role::Button, enabled, format!("{}, type a value", spec.label));
            info.current_text_value = Some(shown.clone());
            info
        });
        let (hovered, focused) = look(&v);
        if hovered {
            painter(ui).rect_filled(value_rect, corner(metric::RADIUS), color::HOVER);
        }
        if focused {
            value_ring = Some(value_rect);
        }
        if v.clicked() {
            ui.data_mut(|d| d.insert_temp(edit_id, Typing { text: shown.clone(), opened: shown.clone(), fresh: true, unselected: true }));
            ui.ctx().request_repaint();
        }
        tooltip(v, "Type a value", why);
    }

    let began = idle && gesture.is_some();

    // The end of a gesture: the button or key is up and no double-click can follow.
    let mut finished = false;
    if let Some(g) = gesture.filter(|_| !held) {
        let wait = g.clicked.map_or(0.0, |at| {
            let delay = ui.ctx().options(|o| o.input_options.max_double_click_delay);
            let pressed_elsewhere =
                ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !rail.contains(p)));
            if pressed_elsewhere { 0.0 } else { at + delay - ui.input(|i| i.time) }
        });
        if wait <= 0.0 {
            finished = !same(*value, g.start);
            gesture = None;
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
    }
    let gesture = gesture.map(|g| Gesture { left: *value, frame, ..g });
    ui.data_mut(|d| d.insert_temp(id, gesture));

    let shown = (spec.show)(*value);
    let number = *value;
    r.widget_info(|| {
        let mut info = WidgetInfo::labeled(egui::Role::Slider, enabled, spec.label);
        info.value = Some(number);
        info.current_text_value = Some(shown.clone());
        info
    });

    let ink = |c: Color32| if enabled { c } else { color::OFF };
    let (hovered, focused) = look(&r);
    let p = painter(ui);
    p.text(top.left_center(), egui::Align2::LEFT_CENTER, spec.label, theme::body(), ink(color::LABEL));
    if ui.data(|d| d.get_temp::<Typing>(edit_id)).is_none() || !enabled {
        let galley = p.layout_no_wrap(shown, theme::body(), Color32::PLACEHOLDER);
        let at = egui::pos2(top.right() - space::XS - galley.size().x, top.center().y - galley.size().y / 2.0);
        p.galley(at, galley, ink(color::TEXT));
    }
    let y = rail.center().y;
    p.line_segment([egui::pos2(travel.min, y), egui::pos2(travel.max, y)], Stroke::new(4.0, ink(color::TRACK)));
    let x = travel.min + spec.share(*value) as f32 * travel.span();
    p.circle_filled(egui::pos2(x, y), if hovered { HANDLE + 1.0 } else { HANDLE }, ink(color::TEXT));
    if focused {
        ring(ui, rail);
    }
    if let Some(rect) = value_ring {
        ring(ui, rect);
    }
    tooltip(r, spec.tip, why);

    Slid { began, changed: *value != before, finished }
}

/// A name that may be long: one line, cut with `…`, the whole of it as tooltip. `quiet`
/// for what only adds to the line above.
pub fn line(ui: &mut Ui, text: &str, quiet: bool) {
    let mut rich = RichText::new(text).color(if quiet { color::LABEL } else { color::TEXT });
    if quiet {
        rich = rich.font(theme::small());
    }
    ui.add(Label::new(rich).truncate().show_tooltip_when_elided(false))
        .on_hover_text(RichText::new(text).font(theme::small()));
}

/// A value row for a name that stands for something longer, such as a folder for its
/// path: the tooltip is `full`, at any length.
pub fn value_row_full(ui: &mut Ui, label: &str, value: &str, full: &str) {
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 24.0), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(24.0);
        ui.add(Label::new(RichText::new(label).color(color::LABEL)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let shown = Label::new(RichText::new(value).color(color::TEXT)).truncate().show_tooltip_when_elided(false);
            let r = ui.add(shown);
            if !full.is_empty() {
                r.on_hover_text(RichText::new(full).font(theme::small()));
            }
        });
    });
}

/// A label, a value beside it and, on the right, a button that changes it. A long value
/// is cut with `…`; `full` is the tooltip of label and value. True when clicked.
pub fn action_row(ui: &mut Ui, label: &str, value: &str, full: &str, button_text: &str, tip: &str) -> bool {
    let mut clicked = false;
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), metric::BUTTON_H), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(metric::BUTTON_H);
        let explained = |r: Response| {
            if !full.is_empty() {
                r.on_hover_text(RichText::new(full).font(theme::small()));
            }
        };
        explained(ui.add(Label::new(RichText::new(label).color(color::LABEL))));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            clicked = button(ui, Kind::Secondary, button_text, tip, None).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let shown = Label::new(RichText::new(value).color(color::TEXT)).truncate().show_tooltip_when_elided(false);
                explained(ui.add(shown));
            });
        });
    });
    clicked
}

/// A running task in a bar, added from the right: the button that stops it (an icon named
/// `cancel`), how far it is where there is room (`share`), and what it does. True when the
/// button was clicked.
pub fn bar_progress(ui: &mut Ui, text: &str, tip: &str, share: Option<f32>, cancel: &str, why: Option<&str>) -> bool {
    limit("tooltip", tip);
    let clicked = icon_button(ui, icons::CLOSE, cancel, cancel, why).clicked();
    if let Some(share) = share {
        let (rect, r) = ui.allocate_exact_size(Vec2::new(64.0, 4.0), Sense::hover());
        r.widget_info(|| {
            let mut info = WidgetInfo::labeled(egui::Role::ProgressIndicator, true, "Progress");
            info.value = Some(f64::from(share));
            info
        });
        let p = painter(ui);
        p.rect_filled(rect, corner(2), color::TRACK);
        let to = rect.left() + rect.width() * share.clamp(0.0, 1.0);
        p.rect_filled(Rect::from_x_y_ranges(rect.left()..=to, rect.y_range()), corner(2), color::ACCENT);
    }
    ui.add(Label::new(RichText::new(text).font(theme::small()).color(color::LABEL)).extend())
        .on_hover_text(RichText::new(tip).font(theme::small()));
    clicked
}

/// How wide `bar_progress` draws, with its bar or without.
pub fn bar_progress_width(ui: &Ui, text: &str, bar: bool) -> f32 {
    let text = ui.painter().layout_no_wrap(text.to_owned(), theme::small(), Color32::PLACEHOLDER).size().x;
    metric::BUTTON_L + space::XS + text + if bar { 64.0 + space::XS } else { 0.0 }
}

/// An outline over the whole window with `text` in its middle.
pub fn drop_outline(ctx: &egui::Context, text: &str) {
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("drop_overlay")));
    let rect = ctx.content_rect().shrink(6.0);
    let radius = corner(metric::RADIUS_POPUP);
    painter.rect_filled(rect, radius, theme::alpha(color::CANVAS, 0.75));
    painter.rect_stroke(rect, radius, Stroke::new(2.0, color::ACCENT), egui::StrokeKind::Inside);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, text, theme::title(), color::TEXT);
}

/// A text the person types: label above, the field over the whole width. A text too long
/// for it ends in `…` and is whole in the tooltip. `label` is its accessible name.
pub fn text_row(ui: &mut Ui, label: &str, tip: &str, hint: &str, text: &mut String, why: Option<&str>) -> Response {
    labeled_field(ui, label, tip, hint, text, why, false)
}

/// `text_row` for a secret: it shows dots only, also to a screen reader.
pub fn secret_row(ui: &mut Ui, label: &str, tip: &str, hint: &str, text: &mut String, why: Option<&str>) -> Response {
    labeled_field(ui, label, tip, hint, text, why, true)
}

fn labeled_field(ui: &mut Ui, label: &str, tip: &str, hint: &str, text: &mut String, why: Option<&str>, secret: bool) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = space::XS;
        let ink = if ui.is_enabled() { color::LABEL } else { color::OFF };
        tooltip(ui.add(Label::new(RichText::new(label).color(ink))), tip, why);
        let (cell, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), metric::BUTTON_H), Sense::hover());
        let mut add = |ui: &mut Ui| boxed_field(ui, cell, row_id(label), label, hint, text, true, secret);
        // A secret is switched off with its field; a text stays readable.
        let field = if secret { ui.add_enabled_ui(why.is_none(), add).inner } else { add(ui) };
        match why {
            Some(why) => field.on_disabled_hover_text(RichText::new(why).font(theme::small())),
            None => field,
        }
    })
    .inner
}

/// Drops what the field of a `text_row` or `secret_row` keeps between frames, the undo
/// history among it.
pub fn forget_row(ctx: &egui::Context, label: &str) {
    ctx.data_mut(|d| {
        d.remove::<egui::text_edit::TextEditState>(row_id(label));
        d.remove::<String>(before_typing(row_id(label)));
    });
}

/// Where the text of a field is kept as it was when the field got the focus.
fn before_typing(id: Id) -> Id {
    id.with("before")
}

fn row_id(label: &str) -> Id {
    Id::unique(("text_row", label))
}

/// One choice out of five or more, or of long names: a drop-down under `label`. Returns
/// the index newly chosen.
pub fn drop_down(ui: &mut Ui, label: &str, chosen: Option<usize>, options: &[String]) -> Option<usize> {
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = space::XS;
        let ink = if ui.is_enabled() { color::LABEL } else { color::OFF };
        ui.add(Label::new(RichText::new(label).color(ink)));
        let now = chosen.and_then(|i| options.get(i)).map_or("Choose", String::as_str);
        let width = ui.available_width();
        let r = egui::ComboBox::from_id_salt(label)
            .width(width)
            .truncate()
            .selected_text(now)
            .show_ui(ui, |ui| {
                for (i, name) in options.iter().enumerate() {
                    if ui.selectable_label(chosen == Some(i), name).clicked() && chosen != Some(i) {
                        picked = Some(i);
                    }
                }
            })
            .response;
        ui.ctx().accesskit_node_builder(r.id, |node| {
            node.set_label(format!("{label}: {now}"));
        });
        ui.data_mut(|d| d.insert_temp(r.id, DropDown));
        if r.has_focus() {
            ring(ui, r.rect);
        }
    });
    picked
}

/// Marks the id of a drop-down.
#[derive(Clone, Copy)]
struct DropDown;

/// Whether a drop-down has the focus: it takes its own keys.
pub fn drop_down_focused(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| ctx.data(|d| d.get_temp::<DropDown>(id)).is_some())
}

/// A fact: label left, value right. A long value is cut with `…`.
pub fn value_row(ui: &mut Ui, label: &str, value: &str, tip: &str) {
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 24.0), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(24.0);
        let name = ui.add(Label::new(RichText::new(label).color(color::LABEL)));
        tooltip(name, tip, None);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let value = ui.add(Label::new(RichText::new(value).color(color::TEXT)).truncate());
            tooltip(value, tip, None);
        });
    });
}

/// An exact time or short text: label left, field right. Returns the committed text.
pub fn field_row(ui: &mut Ui, id: Id, label: &str, value: &str) -> Option<String> {
    const FIELD_W: f32 = 112.0;
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), metric::BUTTON_H), Layout::left_to_right(Align::Center), |ui| {
        let ink = if ui.is_enabled() { color::LABEL } else { color::OFF };
        let name = ui.add(Label::new(RichText::new(label).color(ink)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (field, out) = committed_field(ui, id, value, FIELD_W, true);
            let field = field.labelled_by(name.id);
            if field.has_focus() {
                ring(ui, field.rect);
            }
            out
        })
        .inner
    })
    .inner
}

/// The head of a panel: its title and, on the right, the icon buttons for the whole
/// panel. `icons` adds them from the right edge inwards: the first is the rightmost.
pub fn panel_header(ui: &mut Ui, title: &str, icons: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), metric::BUTTON_L), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(metric::BUTTON_L);
        ui.add(Label::new(RichText::new(title).font(theme::title()).color(color::TEXT)));
        let tagged = UiStackInfo::default().with_tag(PANEL_ICONS);
        ui.scope_builder(UiBuilder::new().ui_stack_info(tagged).layout(Layout::right_to_left(Align::Center)), |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.x = space::XS;
            icons(ui);
        });
    });
}

/// Icon buttons of a panel header that `add` adds from left to right, in the order of
/// Tab, where the header fills from the right.
pub fn icons_in_order(ui: &mut Ui, count: usize, add: impl FnOnce(&mut Ui)) {
    let width = count as f32 * (metric::BUTTON_L + ui.spacing().item_spacing.x) - ui.spacing().item_spacing.x;
    ui.allocate_ui_with_layout(Vec2::new(width, metric::BUTTON_L), Layout::left_to_right(Align::Center), add);
}

/// One step of a panel: divided from the one above by a line, unless it is the first;
/// `heading` only if the content needs a name.
pub fn section(ui: &mut Ui, first: bool, heading: Option<&str>, body: impl FnOnce(&mut Ui)) {
    if !first {
        ui.add_space(metric::PANEL_Y - ui.spacing().item_spacing.y);
        let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(line, 0.0, color::LINE);
        ui.add_space(metric::PANEL_Y - ui.spacing().item_spacing.y);
    }
    if let Some(heading) = heading {
        ui.add(Label::new(RichText::new(heading).font(theme::heading()).color(color::TEXT)));
    }
    body(ui);
}

/// A rarely used group that opens on a click.
pub fn fold(ui: &mut Ui, open: &mut bool, title: &str, body: impl FnOnce(&mut Ui)) {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), metric::BUTTON_H), Sense::click());
    if r.clicked() {
        *open = !*open;
    }
    describe(&r, egui::Role::Button, title, Some(*open));
    let (hovered, focused) = look(&r);
    let ink = |c: Color32| if r.enabled() { c } else { color::OFF };
    let p = painter(ui);
    if hovered {
        p.rect_filled(rect, corner(metric::RADIUS), color::HOVER);
    }
    let y = rect.center().y;
    let chevron = if *open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
    p.text(egui::pos2(rect.left() + space::XS, y), egui::Align2::LEFT_CENTER, chevron, theme::icon(metric::ICON), ink(color::LABEL));
    p.text(egui::pos2(rect.left() + 26.0, y), egui::Align2::LEFT_CENTER, title, theme::heading(), ink(color::TEXT));
    if focused {
        ring(ui, rect);
    }
    if *open {
        body(ui);
    }
}

/// The one short sentence of a panel: a consequence, or an empty state.
pub fn note(ui: &mut Ui, text: &str) {
    limit("panel note", text);
    ui.add(Label::new(RichText::new(text).font(theme::small()).color(color::DIM)).wrap());
}

/// A problem the person must solve: what went wrong and, if it helps, what to do.
pub fn problem(ui: &mut Ui, what: &str, fix: &str) {
    problem_with(ui, what, fix, "");
}

/// A problem whose tooltip holds the `cause` as the system told it.
pub fn problem_with(ui: &mut Ui, what: &str, fix: &str, cause: &str) {
    problem_lines(ui, what, fix, cause, usize::MAX);
}

/// `problem_with`, the second line cut after `fix_rows` lines with the whole as tooltip.
fn problem_lines(ui: &mut Ui, what: &str, fix: &str, cause: &str, fix_rows: usize) {
    let explained = |r: Response| {
        if !cause.is_empty() {
            r.on_hover_text(RichText::new(cause).font(theme::small()));
        }
    };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        ui.add(Label::new(RichText::new(icons::WARNING).font(theme::icon(metric::ICON)).color(color::BAD)));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            // A long file name takes two lines at most, then `…` and the whole as
            // tooltip: the bar must not push the waveform away.
            let mut job = LayoutJob::simple(what.to_owned(), theme::body(), color::TEXT, ui.available_width());
            job.wrap.max_rows = 2;
            explained(ui.add(Label::new(job).wrap()));
            if !fix.is_empty() {
                let mut job = LayoutJob::simple(fix.to_owned(), theme::small(), color::LABEL, ui.available_width());
                job.wrap.max_rows = fix_rows;
                explained(ui.add(Label::new(job).wrap()));
            }
        });
    });
}

/// The bar for a problem of the whole window: what went wrong, how to fix it, and a
/// button to dismiss it. True when that was clicked.
pub fn problem_bar(ui: &mut Ui, what: &str, fix: &str, cause: &str, actions: &[(&str, &str)]) -> (bool, Option<usize>) {
    let (mut dismissed, mut clicked) = (false, None);
    Frame::new().fill(color::CHROME).inner_margin(Margin::symmetric(space::M as i8, space::S as i8)).show(ui, |ui| {
        // In reading order, which is the order of Tab: the text has what the buttons leave.
        ui.horizontal_top(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let buttons = metric::BUTTON_L + actions.iter().map(|a| button_width(ui, a.0) + gap).sum::<f32>();
            let text_w = ui.available_width() - buttons - gap;
            // It can hold what a decoder said, and must leave the waveform its room.
            // Up to 2 points over a tiny window, two lines of it would leave the wave
            // less than 60.
            let fix_rows = if ui.ctx().content_rect().height() < metric::TINY_WINDOW + 2.0 { 1 } else { 2 };
            ui.allocate_ui_with_layout(Vec2::new(text_w, 0.0), Layout::left_to_right(Align::Min), |ui| {
                ui.set_min_width(text_w);
                problem_lines(ui, what, fix, cause, fix_rows);
            });
            dismissed = bar_buttons(ui, buttons, actions, &mut clicked);
        });
    });
    (dismissed, clicked)
}

/// The bar for a fact about the side, on one line. It shows `what`, then `detail` in a
/// quieter color, then the `actions` and a button to close it. A narrow window cuts
/// `detail` first.
/// Returns whether the user clicked the close button, and the index of the clicked action.
pub fn notice_bar(ui: &mut Ui, what: &str, detail: &str, actions: &[(&str, &str)]) -> (bool, Option<usize>) {
    let (mut dismissed, mut clicked) = (false, None);
    Frame::new().fill(color::CHROME).inner_margin(Margin::symmetric(space::M as i8, space::S as i8)).show(ui, |ui| {
        // In reading order, which is the order of Tab: the text has what the buttons leave.
        ui.horizontal_top(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let buttons = metric::BUTTON_L + actions.iter().map(|a| button_width(ui, a.0) + gap).sum::<f32>();
            let text_w = ui.available_width() - buttons - gap;
            ui.allocate_ui_with_layout(Vec2::new(text_w, metric::BUTTON_L), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_size(Vec2::new(text_w, metric::BUTTON_L));
                ui.add(Label::new(RichText::new(what).color(color::TEXT)).truncate());
                if !detail.is_empty() {
                    ui.add(Label::new(RichText::new(detail).color(color::DIM)).truncate());
                }
            });
            dismissed = bar_buttons(ui, buttons, actions, &mut clicked);
        });
    });
    (dismissed, clicked)
}

/// The buttons at the right end of a bar, `width` wide. True when the close button was
/// clicked.
fn bar_buttons(ui: &mut Ui, width: f32, actions: &[(&str, &str)], clicked: &mut Option<usize>) -> bool {
    ui.allocate_ui_with_layout(Vec2::new(width, metric::BUTTON_L), Layout::left_to_right(Align::Center), |ui| {
        for (i, (text, tip)) in actions.iter().enumerate() {
            if button(ui, Kind::Secondary, text, tip, None).clicked() {
                *clicked = Some(i);
            }
        }
        icon_button(ui, icons::CLOSE, "Dismiss", "Dismiss", None).clicked()
    })
    .inner
}

/// A short result over the waveform, centered with its lower edge at `bottom`.
pub fn toast(ctx: &egui::Context, bottom: egui::Pos2, text: &str) {
    egui::Area::new(Id::unique("toast"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(bottom)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(color::BUTTON)
                .stroke(Stroke::new(1.0, color::EDGE))
                .corner_radius(corner(metric::RADIUS_POPUP))
                .inner_margin(Margin::symmetric(space::M as i8, space::S as i8))
                .show(ui, |ui| ui.add(Label::new(RichText::new(text).color(color::TEXT)).extend()));
        });
}

/// A running task: what it does, Cancel, and how far it is. Without a `share`, which
/// nobody can tell, a part of the bar moves along it. True when Cancel was clicked.
pub fn progress(ui: &mut Ui, share: Option<f32>, text: &str) -> bool {
    let share = share.map(|s| s.clamp(0.0, 1.0));
    let mut cancel = false;
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), metric::BUTTON_H), Layout::right_to_left(Align::Center), |ui| {
        cancel = button(ui, Kind::Quiet, "Cancel", "", None).clicked();
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(Label::new(RichText::new(text).color(color::LABEL)).truncate());
        });
    });
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
    r.widget_info(|| {
        let mut info = WidgetInfo::labeled(egui::Role::ProgressIndicator, true, text);
        info.value = share.map(f64::from);
        info
    });
    let p = painter(ui);
    p.rect_filled(rect, corner(2), color::TRACK);
    let (from, to) = match share {
        Some(share) => (0.0, share),
        None => {
            // Once along the bar in a second and a half, entering and leaving it.
            let at = (ui.input(|i| i.time) / 1.5).fract() as f32 * 1.3 - 0.3;
            (at.max(0.0), (at + 0.3).min(1.0))
        }
    };
    let x = |share: f32| rect.left() + rect.width() * share;
    p.rect_filled(Rect::from_x_y_ranges(x(from)..=x(to), rect.y_range()), corner(2), color::ACCENT);
    cancel
}

/// A single-line field whose text is only applied when editing ends (Enter or
/// leaving the field); Escape cancels. While it has focus, the typed text is kept
/// in memory, independent of `current`. Returns the field and the committed text.
pub fn committed_field(ui: &mut Ui, id: Id, current: &str, width: f32, framed: bool) -> (Response, Option<String>) {
    committed(ui, id, current, |ui, text| {
        let mut edit = TextEdit::singleline(text).id(id).desired_width(width).align(egui::Align2::LEFT_CENTER);
        if !framed {
            edit = edit.frame(Frame::NONE.inner_margin(Margin::symmetric(5, 4)));
        }
        ui.add_sized(Vec2::new(width, metric::BUTTON_H), edit)
    })
}

/// The field that `add` draws over the typed text, applied when editing ends.
fn committed(ui: &mut Ui, id: Id, current: &str, add: impl FnOnce(&mut Ui, &mut String) -> Response) -> (Response, Option<String>) {
    let mut buf = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.to_owned());
    let r = add(ui, &mut buf);
    let mut out = None;
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, buf));
    } else {
        if r.lost_focus() && !ui.input(|i| i.key_pressed(Key::Escape)) && buf.trim() != current {
            out = Some(buf);
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }
    (r, out)
}

// ------------------------------------------------------------------ the table

/// The room between the edge of a cell and its text, the same in a field and in plain
/// text, so that the texts of a column stand under each other.
pub const CELL_PAD: f32 = 3.0;

/// How wide `text` is in a cell.
pub fn text_width(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), theme::body(), Color32::PLACEHOLDER).size().x
}

/// The title bar of a table: its name and, beside it, the icon buttons that act on the
/// selected row, at the size of panel icons.
pub fn toolbar(ui: &mut Ui, title: &str, icons: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), metric::BUTTON_L), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(metric::BUTTON_L);
        ui.spacing_mut().item_spacing.x = space::XS;
        ui.add(Label::new(RichText::new(title).font(theme::title()).color(color::TEXT)));
        let tagged = UiStackInfo::default().with_tag(PANEL_ICONS);
        ui.scope_builder(UiBuilder::new().ui_stack_info(tagged).layout(Layout::left_to_right(Align::Center)), icons);
    });
}

/// The column names over a table. Each is (x from the left edge of the head, name,
/// whether that x is where the name ends).
pub fn table_head(ui: &mut Ui, width: f32, names: &[(f32, &str, bool)]) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, metric::HEADER_ROW_H), Sense::hover());
    let p = painter(ui);
    for &(x, name, ends) in names {
        let anchor = if ends { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER };
        p.text(egui::pos2(rect.left() + x, rect.center().y), anchor, name, theme::small(), color::DIM);
    }
    p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, color::LINE));
}

/// One row of a table, to be filled with cells. `name` is what it is called.
pub fn table_row(ui: &mut Ui, width: f32, name: &str, selected: bool) -> (Rect, Response) {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(width, metric::ROW_H), Sense::click());
    describe(&r, egui::Role::Button, name, Some(selected));
    let p = ui.painter().clone();
    if selected {
        p.rect_filled(rect, 0.0, color::HOVER);
        p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 0.0, color::ACCENT);
    } else if ui.rect_contains_pointer(rect) {
        p.rect_filled(rect, 0.0, color::BUTTON);
    }
    p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, color::LINE));
    if r.has_focus() {
        ring(ui, rect.shrink(RING + RING_W));
    }
    (rect, r)
}

/// Plain text in a cell, on the same line as the text of the fields beside it. `quiet`
/// for what is only read; `ends` puts it against the right edge.
pub fn cell_text(ui: &Ui, cell: Rect, text: &str, quiet: bool, selected: bool, ends: bool) {
    // `DIM` is too faint on the selected row's fill.
    let ink = match (quiet, selected) {
        (false, _) => color::TEXT,
        (true, true) => color::LABEL,
        (true, false) => color::DIM,
    };
    let p = painter(ui);
    let galley = p.layout_no_wrap(text.to_owned(), theme::body(), ink);
    let x = if ends { cell.right() - CELL_PAD - galley.size().x } else { cell.left() + CELL_PAD };
    p.galley(egui::pos2(x, cell.center().y - galley.size().y / 2.0), galley, ink);
}

/// The field of a cell: it fills `cell`, has a frame only when `framed` or focused, and
/// its text stays where it is either way. A text too long for it ends in `…` until the
/// field has the focus. `name` is its accessible name.
pub fn cell_field(ui: &mut Ui, cell: Rect, id: Id, name: &str, text: &mut String, framed: bool) -> Response {
    boxed_field(ui, cell, id, name, "", text, framed, false)
}

#[allow(clippy::too_many_arguments)]
fn boxed_field(ui: &mut Ui, cell: Rect, id: Id, name: &str, hint: &str, text: &mut String, framed: bool, secret: bool) -> Response {
    let focused = ui.memory(|m| m.has_focus(id));
    let shown = framed || focused;
    let edge = if shown { color::EDGE } else { color::CLEAR };
    let frame = Frame::new()
        .fill(if shown { color::FIELD } else { color::CLEAR })
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(corner(metric::RADIUS))
        .inner_margin(Margin::symmetric(CELL_PAD as i8 - 1, 0));
    let before = text.clone();
    let mut elided = false;
    let mut cut_short = |ui: &Ui, text: &dyn egui::TextBuffer, width: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.as_str().to_owned(), theme::body(), color::TEXT);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
        let mut galley = ui.fonts_mut(|f| f.layout_job(job));
        elided = galley.elided;
        // An `…` alone says nothing: a cell that narrow stays empty.
        if elided && galley.rows.iter().map(|r| r.glyphs.len()).sum::<usize>() <= 1 {
            galley = ui.fonts_mut(|f| f.layout_no_wrap(String::new(), theme::body(), color::TEXT));
        }
        galley
    };
    let r = ui
        .scope(|ui| {
            // A field is at least as high as a control; in a row it is as high as its cell.
            ui.spacing_mut().interact_size = Vec2::new(0.0, cell.height());
            let mut edit = TextEdit::singleline(text)
                .id(id)
                .frame(frame)
                .font(theme::body())
                .text_color(color::TEXT)
                .desired_width(cell.width())
                .min_size(cell.size())
                .align(egui::Align2::LEFT_CENTER)
                .password(secret);
            if !hint.is_empty() {
                edit = edit.hint_text(hint);
            }
            // A layouter of our own would draw a secret as it is.
            if !focused && !secret {
                edit = edit.layouter(&mut cut_short);
            }
            ui.put(cell, edit)
        })
        .inner;
    ui.ctx().accesskit_node_builder(id, |node| node.set_label(name));
    // Esc ends typing without applying it.
    if r.gained_focus() {
        ui.data_mut(|d| d.insert_temp(before_typing(id), before));
    } else if r.lost_focus() {
        let kept = ui.data_mut(|d| d.remove_temp::<String>(before_typing(id)));
        if let Some(kept) = kept.filter(|_| ui.input(|i| i.key_pressed(Key::Escape))) {
            *text = kept;
        }
    }
    if r.has_focus() {
        ring(ui, cell);
    }
    if elided {
        r.on_hover_text(RichText::new(text.as_str()).font(theme::small()))
    } else {
        r
    }
}

/// A cell field that applies its text like `committed_field`. Returns the committed text.
pub fn cell_time(ui: &mut Ui, cell: Rect, id: Id, name: &str, current: &str, framed: bool, tip: &str) -> (Response, Option<String>) {
    let (r, out) = committed(ui, id, current, |ui, text| cell_field(ui, cell, id, name, text, framed));
    (tooltip(r, tip, None), out)
}

/// The mark of a row whose start the person should check: a warning and `text`, only
/// the warning where there is no room for both. `name` tells it from the marks of other
/// rows and starts with `text`.
pub fn check_mark(ui: &mut Ui, cell: Rect, text: &str, name: &str, tip: &str, icon_only: bool) -> Response {
    let r = ui.interact(cell, ui.scope_id().with(("check", name)), Sense::click());
    describe(&r, egui::Role::Button, name, None);
    let (hovered, focused) = look(&r);
    let p = painter(ui);
    if hovered {
        p.rect_filled(cell, corner(metric::RADIUS), color::BUTTON);
    }
    let y = cell.center().y;
    let x = if icon_only { cell.center().x - metric::ICON / 2.0 } else { cell.left() + CELL_PAD };
    p.text(egui::pos2(x, y), egui::Align2::LEFT_CENTER, icons::WARNING, theme::icon(metric::ICON), color::WARN);
    if !icon_only {
        p.text(egui::pos2(x + metric::ICON + space::XS, y), egui::Align2::LEFT_CENTER, text, theme::body(), color::WARN);
    }
    if focused {
        ring(ui, cell);
    }
    let tip = if icon_only { format!("{text}\n{tip}") } else { tip.to_owned() };
    tooltip(r, &tip, None)
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;

    /// One control in a window with the program's fonts and style. Short frames, so that
    /// two clicks in a row are a double-click.
    fn harness<S: 'static>(state: S, add: impl FnMut(&mut Ui, &mut S) + 'static) -> Harness<'static, S> {
        Harness::builder()
            .with_size([320.0, 200.0])
            .with_step_dt(0.05)
            .with_context_setup(theme::apply)
            .build_ui_state(add, state)
    }

    const PAUSE: SliderSpec = SliderSpec {
        label: "Shortest pause",
        min: 0.25,
        max: 5.0,
        step: 0.05,
        default: 0.8,
        scale: Scale::Log,
        show: |v| format!("{v:.2} s"),
        tip: "The shortest quiet part that counts as a pause",
    };

    #[derive(Default)]
    struct Dial {
        value: f64,
        other: f64,
        changed: u32,
        finished: u32,
    }

    fn dial(value: f64) -> Harness<'static, Dial> {
        harness(Dial { value, other: value, ..Default::default() }, |ui, d| {
            let s = slider(ui, &PAUSE, &mut d.value, None);
            d.changed += u32::from(s.changed);
            d.finished += u32::from(s.finished);
        })
    }

    /// Enough frames for a click to be over and no double-click to follow.
    const SETTLE: usize = 12;

    #[test]
    fn a_disabled_button_says_why() {
        let mut w = harness(0u32, |ui, clicks| {
            *clicks += u32::from(button(ui, Kind::Secondary, "Split again", "Find the pauses again", Some("Open a recording first")).clicked());
        });
        assert!(w.get_by_label("Split again").accesskit_node().is_disabled());
        w.get_by_label("Split again").hover();
        w.run_steps(30);
        assert!(w.query_by_label("Open a recording first").is_some());
        assert!(w.query_by_label("Find the pauses again").is_none());
        w.get_by_label("Split again").click();
        w.run_steps(3);
        assert_eq!(*w.state(), 0);
    }

    #[test]
    fn a_slider_double_click_resets() {
        let mut w = dial(1.6);
        w.get_by_label("Shortest pause").click();
        w.get_by_label("Shortest pause").click();
        w.run_steps(SETTLE);
        assert_eq!(w.state().value, 0.8);
        assert_eq!(w.state().finished, 1);
    }

    #[test]
    fn a_click_on_the_rail_is_one_finished_change() {
        let mut w = dial(1.6);
        w.get_by_label("Shortest pause").click();
        w.run_steps(SETTLE);
        assert_ne!(w.state().value, 1.6);
        assert_eq!(w.state().finished, 1);
    }

    #[test]
    fn a_slider_drag_finishes_once() {
        let mut w = dial(0.8);
        let r = w.get_by_label("Shortest pause").rect();
        let at = |x: f32| egui::pos2(r.left() + x * r.width(), r.center().y);
        w.drag_at(at(0.2));
        for x in [0.3, 0.4, 0.5, 0.6, 0.7] {
            w.hover_at(at(x));
        }
        w.run_steps(SETTLE);
        assert!(w.state().changed >= 4, "{}", w.state().changed);
        assert_eq!(w.state().finished, 0, "still dragging");
        w.drop_at(at(0.7));
        w.run_steps(SETTLE);
        assert_eq!(w.state().finished, 1);
    }

    #[test]
    fn a_slider_value_can_be_typed() {
        // What is typed, where the slider starts, what it then holds.
        for (typed, from, to) in [("1,25", 0.8, 1.25), ("1.23", 0.8, 1.25), ("1.25 s", 0.8, 1.25), ("9", 0.8, 5.0), ("abc", 0.8, 0.8)] {
            let mut w = dial(from);
            w.get_by_label("Shortest pause, type a value").click();
            w.run_steps(3);
            w.event(egui::Event::Text(typed.into()));
            w.key_press(Key::Enter);
            w.run_steps(3);
            assert_eq!(w.state().value, to, "{typed}");
            assert_eq!(w.state().finished, u32::from(to != from), "{typed}");
        }
    }

    #[test]
    fn escape_cancels_a_typed_value() {
        let mut w = dial(0.8);
        w.get_by_label("Shortest pause, type a value").click();
        w.run_steps(3);
        w.event(egui::Event::Text("2".into()));
        w.key_press(Key::Escape);
        w.run_steps(3);
        assert_eq!((w.state().value, w.state().finished), (0.8, 0));
        assert_eq!(w.get_by_label("Shortest pause, type a value").value().as_deref(), Some("0.80 s"));
    }

    #[test]
    fn a_typed_percentage_is_read_as_shown() {
        const SHARE: SliderSpec = SliderSpec {
            label: "Sensitivity",
            min: 0.05,
            max: 0.75,
            step: 0.01,
            default: 0.3,
            scale: Scale::Linear,
            show: |v| format!("{:.0} %", v * 100.0),
            tip: "",
        };
        let mut w = harness(0.3f64, |ui, v| {
            slider(ui, &SHARE, v, None);
        });
        w.get_by_label("Sensitivity, type a value").click();
        w.run_steps(3);
        w.event(egui::Event::Text("45 %".into()));
        w.key_press(Key::Enter);
        w.run_steps(3);
        assert!((*w.state() - 0.45).abs() < 1e-9, "{}", w.state());
    }

    #[test]
    fn arrow_keys_move_only_the_focused_slider() {
        let mut w = harness(Dial { value: 0.8, other: 0.8, ..Default::default() }, |ui, d| {
            d.finished += u32::from(slider(ui, &PAUSE, &mut d.value, None).finished);
            slider(ui, &SliderSpec { label: "Post-roll", ..PAUSE }, &mut d.other, None);
        });
        w.get_by_label("Shortest pause").focus();
        w.run_steps(3);
        w.key_press(Key::ArrowRight);
        w.run_steps(3);
        assert_eq!((w.state().value, w.state().other, w.state().finished), (0.85, 0.8, 1));
        // Up and down change the value too and leave the focus where it is.
        w.key_press(Key::ArrowDown);
        w.run_steps(3);
        assert_eq!((w.state().value, w.state().other, w.state().finished), (0.8, 0.8, 2));
        assert!(w.get_by_label("Shortest pause").is_focused());
    }

    #[test]
    fn a_held_arrow_key_is_one_finished_change() {
        let mut w = dial(0.8);
        w.get_by_label("Shortest pause").focus();
        w.run_steps(3);
        w.key_down(Key::ArrowRight);
        w.key_down(Key::ArrowRight);
        w.run_steps(3);
        assert_eq!((w.state().value, w.state().finished), (0.9, 0));
        w.key_up(Key::ArrowRight);
        w.run_steps(3);
        assert_eq!(w.state().finished, 1);
    }

    #[test]
    fn the_focus_ring_sits_outside() {
        let mut w = harness((), |ui, _| {
            button(ui, Kind::Primary, "Export", "", None);
        });
        w.get_by_label("Export").focus();
        w.run_steps(3);
        let control = w.get_by_label("Export").rect();
        let rings: Vec<egui::Rect> = w
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.stroke.color == color::FOCUS => {
                    assert_eq!(r.stroke_kind, egui::StrokeKind::Outside);
                    assert!(s.clip_rect.contains_rect(control.expand(3.5)), "clipped by {:?}", s.clip_rect);
                    Some(r.rect)
                }
                _ => None,
            })
            .collect();
        assert_eq!(rings.len(), 1);
        let want = control.expand(2.0);
        assert!((rings[0].min - want.min).length() < 0.6 && (rings[0].max - want.max).length() < 0.6, "{:?} / {want:?}", rings[0]);
    }

    #[test]
    fn a_slider_name_starts_with_its_label() {
        let w = dial(0.8);
        let n = w.get_by_label("Shortest pause");
        assert_eq!(n.value().as_deref(), Some("0.80 s"));
    }

    #[test]
    fn a_disabled_slider_keeps_its_name_and_says_why() {
        let mut w = harness(0.8f64, |ui, v| {
            slider(ui, &PAUSE, v, Some("Open a recording first"));
        });
        assert!(w.get_by_label("Shortest pause").accesskit_node().is_disabled());
        w.get_by_label("Shortest pause").hover();
        w.run_steps(30);
        assert!(w.query_by_label("Open a recording first").is_some());
        w.get_by_label("Shortest pause").click();
        w.run_steps(3);
        assert_eq!(*w.state(), 0.8);
    }

    #[test]
    fn checkbox_toggle_and_segments_change_their_value() {
        let mut w = harness((false, false, 0u8, 0u32), |ui, s| {
            checkbox(ui, &mut s.0, "Fade cuts", "", None);
            icon_toggle(ui, &mut s.1, icons::POWER, "Bypass", "Bypass", None);
            s.3 += u32::from(segmented(ui, "Format", &mut s.2, &[(0, "FLAC", ""), (1, "WAV", "")]));
        });
        for name in ["Fade cuts", "Bypass", "WAV", "WAV"] {
            w.get_by_label(name).click();
            w.run_steps(3);
        }
        assert_eq!(*w.state(), (true, true, 1, 1));
    }

    #[test]
    fn a_toggle_that_is_on_has_an_edge_that_hovering_has_not() {
        let edges = |on: bool| {
            let mut w = harness(on, |ui, on| {
                icon_toggle(ui, on, icons::POWER, "Bypass", "Bypass", None);
            });
            w.get_by_label("Bypass").hover();
            w.run_steps(3);
            let shapes = w.output().shapes.iter();
            shapes.filter(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.color == color::FOCUS && r.stroke.width > 0.0)).count()
        };
        assert_eq!(edges(false), 0);
        assert_eq!(edges(true), 1);
    }

    #[test]
    fn an_open_tool_has_a_gray_fill_and_no_blue_edge() {
        let look = |on: bool, hover: bool| {
            let mut w = harness((), move |ui, _| {
                strip_button(ui, icons::POWER, "Split", on, None, None);
            });
            if hover {
                w.get_by_label("Split").hover();
            }
            w.run_steps(3);
            let rects = w.output().shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) => Some((r.fill, r.stroke)),
                _ => None,
            });
            let rects: Vec<_> = rects.collect();
            assert!(rects.iter().all(|(_, s)| s.color != color::FOCUS || s.width == 0.0), "{rects:?}");
            let has = |c| rects.iter().any(|(f, _)| *f == c);
            (has(color::HOVER), has(color::BUTTON))
        };
        assert_eq!(look(false, false), (false, false));
        assert_eq!(look(false, true), (false, true));
        assert_eq!(look(true, false), (true, false));
        assert_eq!(look(true, true), (true, false));
    }

    #[test]
    fn a_value_changed_from_outside_drops_the_pending_gesture() {
        let mut w = dial(1.6);
        w.get_by_label("Shortest pause").click();
        w.run_steps(2);
        assert_ne!(w.state().value, 1.6);
        // An undo, before the double-click delay is over.
        w.state_mut().value = 1.6;
        w.run_steps(SETTLE);
        assert_eq!((w.state().value, w.state().finished), (1.6, 0));
    }

    #[test]
    fn a_slider_that_was_not_drawn_forgets_its_gesture() {
        for drag in [false, true] {
            let mut w = harness((0.25f64, false, 0u32), |ui, s| {
                if !s.1 {
                    s.2 += u32::from(slider(ui, &PAUSE, &mut s.0, None).finished);
                }
            });
            let r = w.get_by_label("Shortest pause").rect();
            if drag {
                w.drag_at(r.left_center());
                w.hover_at(r.center());
                w.run_steps(2);
            } else {
                w.get_by_label("Shortest pause").click();
                w.run_steps(2);
            }
            w.state_mut().1 = true;
            w.run_steps(SETTLE);
            w.drop_at(r.center());
            w.run_steps(SETTLE);
            w.state_mut().1 = false;
            w.run_steps(SETTLE);
            assert_ne!(w.state().0, 0.25);
            assert_eq!(w.state().2, 0, "drag: {drag}");
        }
    }

    #[test]
    fn a_drag_away_and_back_finishes_nothing() {
        let mut w = dial(0.25);
        let r = w.get_by_label("Shortest pause").rect();
        w.drag_at(r.left_center());
        w.hover_at(r.center());
        w.hover_at(r.left_center());
        w.drop_at(r.left_center());
        w.run_steps(SETTLE);
        assert!(w.state().changed >= 2);
        assert_eq!((w.state().value, w.state().finished), (0.25, 0));
    }

    #[test]
    fn a_double_click_at_the_default_finishes_nothing() {
        let mut w = dial(0.8);
        w.get_by_label("Shortest pause").click();
        w.get_by_label("Shortest pause").click();
        w.run_steps(SETTLE);
        assert!(w.state().changed >= 1);
        assert_eq!((w.state().value, w.state().finished), (0.8, 0));
    }

    #[test]
    fn a_value_kept_as_f32_still_finishes() {
        const FINE: SliderSpec = SliderSpec { label: "Fine", min: 0.0, max: 1.0, step: 0.01, scale: Scale::Linear, ..PAUSE };
        let mut w = harness((0.1f32, 0u32), |ui, s| {
            let mut v = f64::from(s.0);
            s.1 += u32::from(slider(ui, &FINE, &mut v, None).finished);
            s.0 = v as f32;
        });
        w.get_by_label("Fine").click();
        w.run_steps(SETTLE);
        assert_ne!(w.state().0, 0.1);
        assert_eq!(w.state().1, 1);
    }

    #[test]
    fn an_untouched_field_writes_nothing_back() {
        let mut w = dial(0.8);
        w.get_by_label("Shortest pause, type a value").click();
        w.run_steps(3);
        w.state_mut().value = 2.0;
        w.run_steps(2);
        w.key_press(Key::Enter);
        w.run_steps(3);
        assert_eq!((w.state().value, w.state().finished), (2.0, 0));
    }

    #[test]
    fn a_press_on_the_rail_wins_over_the_typed_text() {
        let mut w = dial(0.8);
        let r = w.get_by_label("Shortest pause").rect();
        w.get_by_label("Shortest pause, type a value").click();
        w.run_steps(3);
        w.event(egui::Event::Text("2".into()));
        w.run_steps(1);
        w.drag_at(r.left_center());
        w.drop_at(r.left_center());
        w.run_steps(SETTLE);
        assert_eq!((w.state().value, w.state().finished), (0.25, 1));
    }

    #[test]
    fn a_tile_in_a_disabled_ui_keeps_its_tooltip() {
        let mut w = harness((), |ui, _| {
            ui.add_enabled_ui(false, |ui| tile(ui, icons::PLAY, "Recorded", "Play as recorded", false));
        });
        w.get_by_label("Recorded").hover();
        w.run_steps(30);
        assert!(w.query_by_label("Play as recorded").is_some());
    }

    #[test]
    #[should_panic(expected = "This tooltip is much too long")]
    fn a_long_tooltip_is_named_by_the_test() {
        harness((), |ui, _| {
            button(ui, Kind::Quiet, "Go", "This tooltip is much too long to be read at a glance, so it fails", None);
        });
    }

    #[test]
    #[should_panic(expected = "This panel note is much too long")]
    fn a_long_note_is_named_by_the_test() {
        harness((), |ui, _| note(ui, "This panel note is much too long to be one short sentence, so it fails"));
    }

    /// What a cell of `width` paints of a long title.
    fn painted_in_a_cell(width: f32) -> String {
        let mut w = harness("Donaudampfschiff".to_string(), move |ui, text| {
            let cell = Rect::from_min_size(egui::pos2(10.0, 10.0), Vec2::new(width, metric::ROW_H));
            cell_field(ui, cell, Id::unique("cell"), "Title", text, false);
        });
        w.run_steps(3);
        w.output()
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some(t.galley.rows.iter().flat_map(|r| r.glyphs.iter().map(|g| g.chr)).collect::<String>()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_cell_never_shows_an_ellipsis_alone() {
        let cut = painted_in_a_cell(60.0);
        assert!(cut.starts_with('D') && cut.ends_with('…'), "{cut}");
        for width in [14.0, 18.0, 22.0, 26.0] {
            let shown = painted_in_a_cell(width);
            assert!(shown != "…", "{width}: {shown}");
        }
    }
}
