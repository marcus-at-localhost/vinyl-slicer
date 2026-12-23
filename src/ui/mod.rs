//! Shared presentation layer of the window. See docs/ui-design.md.

pub mod icons;
pub mod theme;
pub mod widgets;

/// The style guard: only `theme.rs` sets a color, font size or radius, and only the
/// shared controls style a button (docs/DESIGN.md, "Controls").
#[cfg(test)]
mod style_guard {
    use std::path::{Path, PathBuf};

    /// Files of the window that are not rebuilt yet. Each task of the redesign removes the
    /// files it rebuilds and Task 11 deletes the list; a new file is never added.
    const NOT_YET: &[&str] = &["app.rs", "app/panels.rs", "app/repairs.rs", "app/updates.rs", "app/wave.rs"];

    /// The source with comments and the text inside string and character literals blanked,
    /// line breaks kept, so that brackets and words in them are not mistaken for code.
    fn code_only(source: &str) -> String {
        let s: Vec<char> = source.chars().collect();
        let mut out = s.clone();
        let blank = |out: &mut Vec<char>, a: usize, b: usize| {
            for c in &mut out[a..b] {
                if *c != '\n' {
                    *c = ' ';
                }
            }
        };
        let at = |i: usize| s.get(i).copied().unwrap_or('\0');
        let mut i = 0;
        while i < s.len() {
            let start = i;
            if at(i) == '/' && at(i + 1) == '/' {
                while i < s.len() && s[i] != '\n' {
                    i += 1;
                }
                blank(&mut out, start, i);
            } else if at(i) == '/' && at(i + 1) == '*' {
                while i < s.len() && !(at(i) == '*' && at(i + 1) == '/') {
                    i += 1;
                }
                i = (i + 2).min(s.len());
                blank(&mut out, start, i);
            } else if at(i) == '"' {
                // A raw string ends at a quote followed by as many '#' as it began with.
                let hashes = s[..i].iter().rev().take_while(|c| **c == '#').count();
                let raw = i > hashes && s[i - hashes - 1] == 'r';
                i += 1;
                while i < s.len() {
                    if !raw && s[i] == '\\' {
                        i += 2;
                    } else if s[i] == '"' && (!raw || (1..=hashes).all(|k| at(i + k) == '#')) {
                        break;
                    } else {
                        i += 1;
                    }
                }
                i = i.min(s.len());
                blank(&mut out, start + 1, i);
                i += 1;
            } else if at(i) == '\'' && (at(i + 1) == '\\' || at(i + 2) == '\'') {
                // A character literal; a lifetime has no closing quote and is left alone.
                i += 2;
                while i < s.len() && s[i] != '\'' {
                    i += 1;
                }
                blank(&mut out, start + 1, i.min(s.len()));
                i += 1;
            } else {
                i += 1;
            }
        }
        out.into_iter().collect()
    }

    /// The end of the bracket that opens `s` (its index after the closing one).
    fn closing(s: &str) -> usize {
        let mut depth = 0;
        for (i, c) in s.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return i + 1;
                    }
                }
                _ => {}
            }
        }
        s.len()
    }

    /// The arguments of the call whose bracket opens `s`, split at its top-level commas.
    fn arguments(s: &str) -> Vec<&str> {
        let inside = &s[1..closing(s).saturating_sub(1).max(1)];
        let (mut depth, mut from, mut args) = (0, 0, Vec::new());
        for (i, c) in inside.char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                ',' if depth == 0 => {
                    args.push(inside[from..i].trim());
                    from = i + 1;
                }
                _ => {}
            }
        }
        args.push(inside[from..].trim());
        args
    }

    /// Blanks the body of `Spectro::color`, found by its braces: the level colors of the
    /// spectrogram are the one exception. Without a closing brace nothing is blanked.
    fn without_level_colors(code: &mut String) {
        let Some(start) = code.find("fn color(v: f32) -> Color32 {") else { return };
        let mut depth = 0;
        for (i, c) in code[start..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        let end = start + i;
                        let kept: String = code[start..end].chars().map(|c| if c == '\n' { c } else { ' ' }).collect();
                        code.replace_range(start..end, &kept);
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    /// Every styling of its own in `source`, the file `name` under src/, as (line, rule).
    fn findings(name: &str, source: &str) -> Vec<(usize, &'static str)> {
        const RULES: &[&str] = &[
            "Color32::", "from_rgb(", "from_rgba", "from_gray(", "FontId::", "CornerRadius::same(", ".size(", ".color(",
            ".fill(", ".corner_radius(", "rect_filled", "rect_stroke", "Button::", ".button(", ".small_button(",
            ".selectable_label(", "visuals_mut", "style_mut",
        ];
        let mut code = code_only(source);
        if name == "app.rs" {
            without_level_colors(&mut code);
        }
        let number = |arg: &str| arg.trim_start().starts_with(|c: char| c.is_ascii_digit());
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let mut found = Vec::new();
        for &rule in RULES {
            for (at, _) in code.match_indices(rule) {
                // `PointerButton::` is not `Button::`.
                if rule.starts_with(word) && code[..at].ends_with(word) {
                    continue;
                }
                let rest = &code[at + rule.len()..];
                let bad = match rule {
                    "CornerRadius::same(" | ".size(" => number(rest),
                    // Without an argument it reads a color.
                    ".color(" => !rest.trim_start().starts_with(')'),
                    // A number fills samples, not a shape.
                    ".fill(" => !(number(rest) || rest.trim_start().starts_with('-')),
                    "rect_filled" | "rect_stroke" => rest.starts_with('(') && arguments(rest).get(1).is_some_and(|a| number(a)),
                    _ => true,
                };
                if bad {
                    found.push((code[..at].matches('\n').count() + 1, rule));
                }
            }
        }
        found.sort();
        found
    }

    fn sources(dir: &Path, into: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, into);
            } else if path.extension().is_some_and(|e| e == "rs") {
                into.push(path);
            }
        }
    }

    #[test]
    fn the_window_sets_no_style_of_its_own() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![src.join("app.rs")];
        sources(&src.join("app"), &mut files);
        let mut bad = Vec::new();
        let mut names = Vec::new();
        for file in files {
            let name = file.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
            if !NOT_YET.contains(&name.as_str()) {
                for (line, what) in findings(&name, &std::fs::read_to_string(&file).unwrap()) {
                    bad.push(format!("src/{name}:{line}: {what}"));
                }
            }
            names.push(name);
        }
        for name in NOT_YET {
            assert!(names.iter().any(|n| n == name), "NOT_YET names a file that is gone: {name}");
        }
        assert!(bad.is_empty(), "style belongs in src/ui/theme.rs and src/ui/widgets.rs:\n{}", bad.join("\n"));
    }

    /// For each rule one snippet that breaks it and one, close to it, that does not.
    #[test]
    fn each_rule_has_an_offending_and_an_allowed_snippet() {
        let cases = [
            ("Color32::", "let a = Color32::WHITE;", "fn tint(c: Color32) -> Color32 { c }"),
            ("from_rgb(", "let a = Rgba::from_rgb(1.0, 0.0, 0.0);", "let a = color::CANVAS;"),
            ("from_rgba", "let a = Rgba::from_rgba_premultiplied(r, g, b, a);", "let a = theme::alpha(color::CANVAS, 0.5);"),
            ("from_gray(", "let a = Rgba::from_gray(0.5);", "let a = gray(0.5);"),
            ("FontId::", "let f = FontId::proportional(12.0);", "let f: FontId = theme::small();"),
            ("CornerRadius::same(", "let r = CornerRadius::same( 4);", "let r = CornerRadius::same(metric::RADIUS);"),
            (".size(", "Spinner::new().size(16.0)", "let s = galley.size();"),
            (".color(", "RichText::new(\"x\").font(f)\n.color(color::DIM)", "label(tone.color()); Spectro::color(v)"),
            (".fill(", "Frame::new().fill(color::CHROME)", "band_energy.fill(0.0);"),
            (".corner_radius(", "frame.corner_radius(metric::RADIUS)", "let c = theme::corner_radius();"),
            ("rect_filled", "p.rect_filled(Rect::from_x_y_ranges(a..=b, y), 3.0, color::TEXT);", "p.rect_filled(rect, CornerRadius::ZERO, color::TEXT);"),
            ("rect_stroke", "p.rect_stroke(\n    r.expand(2.0),\n    4,\n    stroke,\n    StrokeKind::Inside,\n);", "p.rect_stroke(r.expand(2.0), radius, Stroke::new(1.0, color::LINE), kind);"),
            ("Button::", "ui.add(egui::Button::selectable(on, \"x\"))", "let held = i.pointer.button_down(PointerButton::Primary); ButtonKind::Quiet"),
            (".button(", "if ui.button(\"Load\").clicked() {}", "w::button(ui, kind, \"Load\", \"\", None)"),
            (".small_button(", "ui.small_button(\"x\")", "w::icon_button(ui, icons::CLOSE, \"Close\", \"\", None)"),
            (".selectable_label(", "ui.selectable_label(on, \"x\")", "w::segmented(ui, \"\", &mut on, &options)"),
            ("visuals_mut", "ui.visuals_mut().override_text_color = None;", "let v = ui.visuals();"),
            ("style_mut", "ui.style_mut().wrap_mode = None;", "let s = ui.style();"),
        ];
        for (rule, offending, allowed) in cases {
            assert!(findings("app/x.rs", offending).iter().any(|(_, what)| *what == rule), "{rule} missed in {offending}");
            assert_eq!(findings("app/x.rs", allowed), [], "{rule}");
        }
    }

    #[test]
    fn the_guard_reports_lines_and_skips_comments_and_strings() {
        let source = r##"// Button::new( in a comment
/* ui.button("x") */
let a = ("Color32::WHITE", ')', r#"FontId::"#);
let b = FontId::proportional(12.0);
"##;
        assert_eq!(findings("app/x.rs", source), [(4, "FontId::")]);
    }

    #[test]
    fn only_the_level_colors_in_app_rs_are_exempt() {
        let source = "impl Spectro {
    fn color(v: f32) -> Color32 {
        if v > 0.0 {
            return Color32::from_rgb(1, 2, 3);
    }
        Color32::BLACK
    }
}
fn other() { let a = Color32::WHITE; }
";
        assert_eq!(findings("app.rs", source), [(9, "Color32::")]);
        assert_eq!(findings("app/x.rs", source).len(), 4);
        // Without a closing brace nothing is blanked to the end of the file.
        let open = "fn color(v: f32) -> Color32 {\nlet a = Color32::WHITE;\n";
        assert_eq!(findings("app.rs", open), [(2, "Color32::")]);
    }
}
