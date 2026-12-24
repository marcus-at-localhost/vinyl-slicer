//! The folder of the program's settings, and what the window remembers about its view,
//! kept in `window.txt` there.
//! Anything that cannot be read is the default, and a failed save is left at that: the
//! view is not worth a message.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const FILE: &str = "window.txt";

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// 0 = waveform only, 1 = spectrogram only.
    pub mix: f32,
    /// The folding sections that are open.
    pub open_folds: BTreeSet<String>,
}

impl Default for Window {
    fn default() -> Self {
        Self { mix: 0.5, open_folds: BTreeSet::new() }
    }
}

// Tests never reach the folder of the person: they have none unless one sets its own.
#[cfg(test)]
thread_local! {
    pub static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Where settings are read and written: %APPDATA%\vinyl-slicer. None under test unless
/// the test set a folder of its own.
pub fn dir() -> Option<PathBuf> {
    #[cfg(test)]
    return TEST_DIR.with_borrow(Clone::clone);
    #[cfg(not(test))]
    {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        Some(base.join("vinyl-slicer"))
    }
}

impl Window {
    pub fn parse(text: &str) -> Self {
        let mut w = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "mix" => {
                    if let Some(mix) = v.parse::<f32>().ok().filter(|m| m.is_finite()) {
                        w.mix = mix.clamp(0.0, 1.0);
                    }
                }
                "open_folds" => w.open_folds = v.split(',').map(str::trim).filter(|f| !f.is_empty()).map(String::from).collect(),
                _ => {}
            }
        }
        w
    }

    pub fn to_text(&self) -> String {
        let folds: Vec<&str> = self.open_folds.iter().map(String::as_str).collect();
        format!("mix={}\nopen_folds={}\n", self.mix, folds.join(","))
    }

    pub fn load() -> Self {
        dir().map(|d| Self::load_from(&d)).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(d) = dir() {
            self.save_to(&d);
        }
    }

    fn load_from(dir: &Path) -> Self {
        std::fs::read(dir.join(FILE)).map(|b| Self::parse(&String::from_utf8_lossy(&b))).unwrap_or_default()
    }

    fn save_to(&self, dir: &Path) {
        let _ = std::fs::create_dir_all(dir);
        let _ = crate::export::replace_file(&dir.join(FILE), self.to_text().as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vinyl-slicer-prefs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn window_settings_survive_a_round_trip() {
        let w = Window { mix: 0.25, open_folds: ["own-tags".to_string()].into() };
        assert_eq!(Window::parse(&w.to_text()), w);
        assert_eq!(Window::parse("mix=abc").mix, 0.5);
        assert_eq!(Window::parse("mix=7").mix, 1.0);
    }

    #[test]
    fn what_cannot_be_read_is_the_default() {
        assert_eq!(Window::parse(""), Window::default());
        assert_eq!(Window::default().mix, 0.5);
        assert_eq!(Window::parse("mix=NaN").mix, 0.5);
        assert_eq!(Window::parse("mix=inf").mix, 0.5);
        assert_eq!(Window::parse("mix=-3").mix, 0.0);
        let w = Window::parse("garbage\nmix=0.75\nfuture=1\nopen_folds= a, ,b\n");
        assert_eq!(w, Window { mix: 0.75, open_folds: ["a".to_string(), "b".to_string()].into() });
    }

    #[test]
    fn the_file_is_written_and_read_in_its_folder() {
        let dir = temp("file");
        assert_eq!(Window::load_from(&dir), Window::default(), "no file yet");
        let w = Window { mix: 1.0, open_folds: ["own-tags".to_string()].into() };
        w.save_to(&dir);
        assert!(dir.join("window.txt").is_file());
        assert_eq!(Window::load_from(&dir), w);
        // Damaged bytes cost only their own line.
        std::fs::write(dir.join("window.txt"), b"\xff\xfe\x00\nmix=0.25\n").unwrap();
        assert_eq!(Window::load_from(&dir).mix, 0.25);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_save_replaces_the_file_as_a_whole() {
        let dir = temp("whole");
        let old = Window { mix: 0.25, ..Window::default() };
        old.save_to(&dir);
        // Another name of the old file: written into, it would change too.
        std::fs::hard_link(dir.join(FILE), dir.join("old.txt")).unwrap();
        let new = Window { mix: 1.0, ..Window::default() };
        new.save_to(&dir);
        assert_eq!(Window::load_from(&dir), new);
        assert_eq!(std::fs::read_to_string(dir.join("old.txt")).unwrap(), old.to_text());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no temporary file is left");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_save_that_fails_is_silent() {
        let file = temp("blocked");
        std::fs::write(&file, "a file where the folder should be").unwrap();
        Window::default().save_to(&file);
        assert_eq!(Window::load_from(&file), Window::default());
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn tests_never_reach_the_folder_of_the_person() {
        assert_eq!(dir(), None);
        assert_eq!(Window::load(), Window::default());
        Window { mix: 0.0, ..Default::default() }.save();
        assert_eq!(Window::load(), Window::default());
    }
}
