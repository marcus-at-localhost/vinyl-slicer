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

    /// Whether the method chain after `RichText::new(…)` sets a color.
    fn colors_the_text(after_new: &str) -> bool {
        let mut rest = after_new[closing(after_new)..].trim_start();
        while let Some(call) = rest.strip_prefix('.') {
            let Some(open) = call.find('(') else { return false };
            let name = call[..open].trim();
            if name == "color" {
                return true;
            }
            if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return false;
            }
            rest = call[open + closing(&call[open..])..].trim_start();
        }
        false
    }

    /// Every styling of its own in `source`, as (line, what).
    fn findings(source: &str) -> Vec<(usize, &'static str)> {
        let mut code = code_only(source);
        // The level colors of the spectrogram are the one exception.
        if let Some(a) = code.find("fn color(v: f32) -> Color32 {") {
            let b = code[a..].find("\n    }").map_or(code.len(), |b| a + b);
            let kept: String = code[a..b].chars().map(|c| if c == '\n' { c } else { ' ' }).collect();
            code.replace_range(a..b, &kept);
        }
        let number = |rest: &str| rest.trim_start().starts_with(|c: char| c.is_ascii_digit());
        let mut found = Vec::new();
        for what in ["from_rgb(", "from_rgba", "from_gray(", "FontId::", "CornerRadius::same(", ".size(", "RichText::new(", "Button::new("] {
            for (at, _) in code.match_indices(what) {
                let rest = &code[at + what.len()..];
                let bad = match what {
                    "CornerRadius::same(" | ".size(" => number(rest),
                    "RichText::new(" => colors_the_text(&code[at + what.len() - 1..]),
                    _ => true,
                };
                if bad {
                    let what = if what == "RichText::new(" { "RichText::new(…).color(" } else { what };
                    found.push((code[..at].matches('\n').count() + 1, what));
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
                for (line, what) in findings(&std::fs::read_to_string(&file).unwrap()) {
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

    #[test]
    fn the_guard_finds_each_kind_of_styling() {
        let source = r##"let a = Color32::from_rgb(1, 2, 3);
let b = FontId::proportional(12.0);
let c = CornerRadius::same(4) ;
let d = egui::Spinner::new().size( 16.0);
let e = RichText::new(format!("({})", x))
    .font(theme::small())
    .color(color::DIM);
let f = Button::new("Load");
// Button::new( in a comment
let g = ("Button::new(", ')', r#"FontId::"#);
let h = (CornerRadius::same(metric::RADIUS), galley.size(), Color32::WHITE);
let i = RichText::new("x").font(f); p.rect_filled(r, 0.0, color::HOVER);
impl Spectro {
    fn color(v: f32) -> Color32 {
        Color32::from_rgb(1, 2, 3)
    }
}
"##;
        assert_eq!(
            findings(source),
            [(1, "from_rgb("), (2, "FontId::"), (3, "CornerRadius::same("), (4, ".size("), (5, "RichText::new(…).color("), (8, "Button::new(")]
        );
    }
}
