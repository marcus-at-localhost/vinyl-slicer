//! The design system in one place: color roles, type scale, spacing and control
//! metrics, after docs/DESIGN.md, "Look". Feature code uses these names instead of raw
//! colors or sizes.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Margin, Stroke, TextStyle, Vec2,
};

/// Color roles of the one dark theme.
pub mod color {
    use eframe::egui::Color32;

    /// Nothing painted: the empty pixels of the spectrogram.
    pub const CLEAR: Color32 = Color32::TRANSPARENT;
    /// Behind the waveform.
    pub const CANVAS: Color32 = Color32::from_rgb(0x12, 0x12, 0x13);
    /// Bars, panels, strip.
    pub const CHROME: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1F);
    /// Inputs, segmented control, tiles.
    pub const FIELD: Color32 = Color32::from_rgb(0x16, 0x16, 0x17);
    /// Gray buttons.
    pub const BUTTON: Color32 = Color32::from_rgb(0x30, 0x30, 0x32);
    /// Hovered, selected tool, row or segment.
    pub const HOVER: Color32 = Color32::from_rgb(0x3B, 0x3B, 0x3E);
    /// Section lines.
    pub const LINE: Color32 = Color32::from_rgb(0x2D, 0x2D, 0x2F);
    /// Outline of drop-downs and popups.
    pub const EDGE: Color32 = Color32::from_rgb(0x4A, 0x4A, 0x4D);
    pub const TRACK: Color32 = Color32::from_rgb(0x70, 0x70, 0x74);

    /// Titles, values, button text.
    pub const TEXT: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE5);
    /// Control labels, icons, waveform.
    pub const LABEL: Color32 = Color32::from_rgb(0xBD, 0xBD, 0xC0);
    /// Notes and footer; not on `HOVER`.
    pub const DIM: Color32 = Color32::from_rgb(0xA0, 0xA0, 0xA4);
    pub const OFF: Color32 = Color32::from_rgb(0x63, 0x63, 0x67);

    /// Fill of primary buttons and of Save, under `ON_PRIMARY` text. Darker when hovered,
    /// because white is not readable on a lighter blue.
    pub const PRIMARY: Color32 = Color32::from_rgb(0x0B, 0x78, 0xB0);
    pub const PRIMARY_HOVER: Color32 = Color32::from_rgb(0x08, 0x69, 0x9B);
    pub const ON_PRIMARY: Color32 = Color32::WHITE;
    /// Selection tint, checked boxes, progress. Marks on it are `CANVAS`.
    pub const ACCENT: Color32 = Color32::from_rgb(0x2A, 0xAB, 0xEE);
    pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x4D, 0xB9, 0xF1);
    /// Focus ring, selection frame, selected tiles, "changed" dot.
    pub const FOCUS: Color32 = Color32::from_rgb(0x7C, 0xCB, 0xF5);
    /// The accent at 28 %: selected text, the fill of the old progress bars.
    pub const TINT: Color32 = Color32::from_rgba_unmultiplied_const(ACCENT.r(), ACCENT.g(), ACCENT.b(), 71);

    /// Status and meter only, like `WARN` and `BAD`.
    pub const OK: Color32 = Color32::from_rgb(0x5F, 0xBF, 0x8A);
    pub const WARN: Color32 = Color32::from_rgb(0xE3, 0xA8, 0x3C);
    pub const BAD: Color32 = Color32::from_rgb(0xF0, 0x70, 0x6A);
}

/// Type scale in logical pixels (scaled with the window's UI zoom).
pub mod size {
    pub const TITLE: f32 = 15.0;
    pub const HEADING: f32 = 13.0;
    pub const BODY: f32 = 13.0;
    pub const SMALL: f32 = 12.0;
}

/// Spacing scale.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
}

/// Control metrics.
pub mod metric {
    pub const TOP_H: f32 = 44.0;
    pub const PANEL_W: f32 = 280.0;
    pub const STRIP_W: f32 = 48.0;
    pub const TABLE_H: f32 = 244.0;
    /// Height of the track table in a window under `LOW_WINDOW` high.
    pub const TABLE_H_LOW: f32 = 180.0;
    pub const LOW_WINDOW: f32 = 760.0;
    /// Under this window height, as at a large zoom, the table shows two rows only and
    /// the waveform gives up margins.
    pub const TINY_WINDOW: f32 = 500.0;
    /// The table there: margin, actions, head and two rows, 2 apart.
    pub const TABLE_H_TINY: f32 = 122.0;
    /// Under this window height a panel pins its last section at the bottom.
    pub const SHORT_WINDOW: f32 = 900.0;
    /// A window narrower than this drops the format from the footer.
    pub const NARROW_WINDOW: f32 = 1200.0;
    pub const FOOT_H: f32 = 36.0;
    /// Width of a dialog's content.
    pub const DIALOG_W: f32 = 340.0;
    /// The same for a dialog with a long text.
    pub const DIALOG_TEXT_W: f32 = 560.0;

    /// Height of buttons, fields and segmented controls.
    pub const BUTTON_H: f32 = 28.0;
    /// Primary, full-width and icon buttons.
    pub const BUTTON_L: f32 = 32.0;
    pub const STRIP_ICON: f32 = 36.0;
    pub const TILE_H: f32 = 54.0;
    /// Rows of the track table.
    pub const ROW_H: f32 = 28.0;
    pub const HEADER_ROW_H: f32 = 26.0;
    /// Corners of controls.
    pub const RADIUS: u8 = 6;
    /// Corners of popups and dialogs.
    pub const RADIUS_POPUP: u8 = 8;
    pub const PANEL_X: f32 = 20.0;
    pub const PANEL_Y: f32 = 14.0;

    /// Icons in bars.
    pub const ICON_BAR: f32 = 19.0;
    pub const ICON_STRIP: f32 = 21.0;
    /// Icons in panels, dialogs and the table.
    pub const ICON: f32 = 16.0;
}

/// A bar or panel.
pub fn chrome(margin: Margin) -> egui::Frame {
    egui::Frame::new().fill(color::CHROME).inner_margin(margin)
}

/// The space of the waveform and of the empty start.
pub fn canvas() -> egui::Frame {
    egui::Frame::new().fill(color::CANVAS)
}

/// A dialog, on the color of the panels whose controls it holds.
pub fn dialog() -> egui::Frame {
    chrome(Margin::same(space::L as i8))
        .stroke(Stroke::new(1.0, color::EDGE))
        .corner_radius(CornerRadius::same(metric::RADIUS_POPUP))
}

/// Family names of the bundled faces beside the proportional one.
const SEMIBOLD: &str = "inter-semibold";
const ICONS: &str = "phosphor";

fn named(name: &str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(name.into()))
}

pub fn title() -> FontId {
    named(SEMIBOLD, size::TITLE)
}
/// Headings and button text.
pub fn heading() -> FontId {
    named(SEMIBOLD, size::HEADING)
}
/// Body text, times and numbers: the bundled Inter has tabular digits.
pub fn body() -> FontId {
    FontId::proportional(size::BODY)
}
pub fn small() -> FontId {
    FontId::proportional(size::SMALL)
}
/// An icon on its own, centered in its box.
pub fn icon(size: f32) -> FontId {
    named(ICONS, size)
}

/// Inter 4.1 and Phosphor 2.1.2, both subsets built by assets/subset-fonts.py
/// (licenses beside them in assets/).
const INTER_REGULAR: &[u8] = include_bytes!("../../assets/inter-regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../assets/inter-semibold.ttf");
const PHOSPHOR: &[u8] = include_bytes!("../../assets/phosphor-subset.ttf");

/// An icon inside a text is this much larger than the letters around it ...
const INLINE_ICON_SCALE: f32 = 1.2;
/// ... and moved down so that it is centered on their capitals (the icon's center is
/// 0.4375 em above the baseline, Inter's capitals are centered 0.364 em above it).
const INLINE_ICON_DROP: f32 = 0.4375 - 0.364 / INLINE_ICON_SCALE;

/// egui's own faces stay behind ours, for characters neither Inter nor Phosphor has.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let inline = FontTweak { scale: INLINE_ICON_SCALE, y_offset_factor: INLINE_ICON_DROP, ..Default::default() };
    for (name, data) in [
        ("inter-regular", FontData::from_static(INTER_REGULAR)),
        (SEMIBOLD, FontData::from_static(INTER_SEMIBOLD)),
        (ICONS, FontData::from_static(PHOSPHOR)),
        // The icons live in the Private Use Area, so as a fallback face they render
        // inside ordinary text: one string can hold an icon and its label.
        ("phosphor-inline", FontData::from_static(PHOSPHOR).tweak(inline)),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(data));
    }
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let family = |first: &str| {
        let mut list = vec![first.to_owned(), "phosphor-inline".to_owned()];
        list.extend(fallback.iter().cloned());
        list
    };
    let (regular, semibold) = (family("inter-regular"), family(SEMIBOLD));
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), semibold);
    fonts.families.insert(FontFamily::Name(ICONS.into()), vec![ICONS.to_owned()]);
    fonts
}

/// Installs fonts and the style on the context; called once at start.
pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.all_styles_mut(style);
}

fn style(s: &mut egui::Style) {
    use color::*;
    s.text_styles = [
        (TextStyle::Small, small()),
        (TextStyle::Body, body()),
        (TextStyle::Button, heading()),
        (TextStyle::Heading, title()),
        (TextStyle::Monospace, body()),
    ]
    .into();

    let sp = &mut s.spacing;
    sp.item_spacing = Vec2::new(space::S, space::S);
    sp.button_padding = Vec2::new(10.0, 4.0);
    sp.interact_size = Vec2::new(40.0, metric::BUTTON_H);
    sp.window_margin = Margin::same(12);
    sp.menu_margin = Margin::same(8);
    sp.slider_width = 150.0;
    sp.text_edit_width = 180.0;
    sp.icon_width = 16.0;
    sp.icon_width_inner = 9.0;
    sp.icon_spacing = 8.0;
    sp.combo_height = 240.0;
    // What scrolls says so: its thin bar shows without the pointer over it.
    sp.scroll.dormant_handle_opacity = sp.scroll.active_handle_opacity;

    let v = &mut s.visuals;
    *v = egui::Visuals::dark();
    v.panel_fill = CHROME;
    v.window_fill = BUTTON;
    v.window_stroke = Stroke::new(1.0, EDGE);
    v.window_corner_radius = CornerRadius::same(metric::RADIUS_POPUP);
    v.menu_corner_radius = CornerRadius::same(metric::RADIUS_POPUP);
    v.extreme_bg_color = FIELD;
    v.text_edit_bg_color = Some(FIELD);
    v.faint_bg_color = FIELD;
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARN;
    v.error_fg_color = BAD;
    v.weak_text_color = Some(DIM);
    v.selection.bg_fill = TINT;
    // egui outlines a focused text field with this stroke: the focus must be clearly visible.
    v.selection.stroke = Stroke::new(1.5, FOCUS);
    v.text_cursor.stroke = Stroke::new(2.0, FOCUS);
    v.grid.striped = false;
    v.table.striped = false;
    v.slider_trailing_fill = true;
    v.collapsing_header_frame = false;
    v.indent_has_left_vline = false;

    let r = CornerRadius::same(metric::RADIUS);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = CHROME;
    w.noninteractive.weak_bg_fill = CHROME;
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.noninteractive.corner_radius = r;

    w.inactive.bg_fill = BUTTON;
    w.inactive.weak_bg_fill = BUTTON;
    w.inactive.bg_stroke = Stroke::new(1.0, EDGE);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.corner_radius = r;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = HOVER;
    w.hovered.weak_bg_fill = HOVER;
    w.hovered.bg_stroke = Stroke::new(1.0, EDGE);
    w.hovered.fg_stroke = Stroke::new(1.5, TEXT);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;

    // Pressed and keyboard-focused widgets: the focus outline keeps focus visible.
    w.active.bg_fill = HOVER;
    w.active.weak_bg_fill = HOVER;
    w.active.bg_stroke = Stroke::new(1.5, FOCUS);
    w.active.fg_stroke = Stroke::new(2.0, TEXT);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;

    w.open.bg_fill = HOVER;
    w.open.weak_bg_fill = HOVER;
    w.open.bg_stroke = Stroke::new(1.0, EDGE);
    w.open.fg_stroke = Stroke::new(1.0, TEXT);
    w.open.corner_radius = r;
}

/// A color with reduced opacity, for tints over the canvas.
pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The tint that paints a picture (the spectrogram) at `opacity`, its colors unchanged.
pub fn image_tint(opacity: f32) -> Color32 {
    Color32::WHITE.gamma_multiply(opacity)
}

/// The contrast ratio of two opaque colors (WCAG 2), from 1 to 21.
#[cfg(test)]
pub fn contrast(a: Color32, b: Color32) -> f32 {
    fn luminance(c: Color32) -> f32 {
        let linear = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
    }
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_palette_reaches_its_contrast() {
        use color::*;
        for (what, a, b, min) in [
            ("primary text", ON_PRIMARY, PRIMARY, 4.5), ("primary text, hovered", ON_PRIMARY, PRIMARY_HOVER, 4.5),
            ("primary button", PRIMARY, CHROME, 3.0), ("check mark", CANVAS, ACCENT, 3.0), ("check mark, hovered", CANVAS, ACCENT_HOVER, 3.0),
            ("text", TEXT, HOVER, 4.5), ("label", LABEL, HOVER, 4.5), ("note", DIM, CHROME, 4.5),
            ("bad", BAD, CHROME, 4.5), ("track", TRACK, CHROME, 3.0),
            ("focus", FOCUS, HOVER, 3.0), ("frame on its outline", FOCUS, CANVAS, 3.0),
        ] {
            assert!(contrast(a, b) >= min, "{what}: {:.2}", contrast(a, b));
        }
        assert_eq!(ACCENT, Color32::from_rgb(0x2A, 0xAB, 0xEE));
    }

    /// A context with the program's fonts, after the pass that loads them.
    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        apply(&ctx);
        // Nothing is painted, so the font texture is dropped on purpose.
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        ctx
    }

    fn width(ctx: &egui::Context, font: FontId, text: &str) -> f32 {
        ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, Color32::WHITE).size().x)
    }

    /// Inter's own hinting makes 13-pixel text taller at the same width: it looks condensed.
    #[test]
    fn inter_is_bundled_without_hinting() {
        for font in [INTER_REGULAR, INTER_SEMIBOLD] {
            let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
            for entry in font[12..12 + 16 * tables].chunks(16) {
                assert!(![b"cvt ", b"fpgm", b"prep"].iter().any(|t| entry.starts_with(*t)), "{:?}", &entry[..4]);
            }
        }
    }

    #[test]
    fn digits_have_one_width_in_both_inter_faces() {
        let ctx = context();
        // body and small are Regular, heading and title are SemiBold.
        for font in [body(), small(), heading(), title()] {
            for d in '0'..='9' {
                assert_eq!(width(&ctx, font.clone(), &d.to_string()), width(&ctx, font.clone(), "0"), "{d} in {font:?}");
            }
            // Shaped as a whole, so kerning must not pull times or values apart.
            for (a, b) in [("11:11.11", "00:00.00"), ("17:47,71", "00:00,00"), ("\u{2212}11.4", "+00.0"), ("7.1 7:4", "0.0 0:0")] {
                assert_eq!(width(&ctx, font.clone(), a), width(&ctx, font.clone(), b), "{a} / {b} in {font:?}");
            }
        }
        assert!(width(&ctx, heading(), "Tracks") > width(&ctx, body(), "Tracks"), "heading is SemiBold");
    }

    #[test]
    fn the_icon_font_has_every_icon() {
        let ctx = context();
        let codes: Vec<char> = include_str!("icons.rs")
            .split("\\u{")
            .skip(1)
            .map(|s| char::from_u32(u32::from_str_radix(&s[..s.find('}').unwrap()], 16).unwrap()).unwrap())
            .collect();
        assert!(codes.len() > 20);
        for c in codes {
            assert!(ctx.fonts_mut(|f| f.has_glyph(&icon(metric::ICON), c)), "U+{:04X}", c as u32);
        }
    }
}
