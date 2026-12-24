//! The license texts of the program, its fonts and its libraries. They are in the
//! program, because the licenses ask that each copy carries them.

use std::sync::LazyLock;

/// Each part with its text. `assets/collect-licenses.py` builds the last one.
const PARTS: [(&str, &str); 4] = [
    ("Vinyl Slicer", include_str!("../LICENSE")),
    ("Inter font", include_str!("../assets/INTER-LICENSE.txt")),
    ("Phosphor icons", include_str!("../assets/PHOSPHOR-LICENSE.txt")),
    ("Rust libraries", include_str!("../assets/third-party-licenses.txt")),
];

/// All texts, each below the name of its part.
pub fn text() -> &'static str {
    static TEXT: LazyLock<String> = LazyLock::new(|| {
        let rule = "=".repeat(40);
        PARTS.iter().map(|(name, text)| format!("{rule}\n{name}\n{rule}\n\n{}\n\n", text.trim())).collect()
    });
    &TEXT
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_part_has_its_notice() {
        let all = text();
        for notice in ["The Inter Project Authors", "SIL OPEN FONT LICENSE", "Phosphor Icons", "The Rust Project Contributors", "Mozilla Public License", "Apache License", "Emil Ernerfeldt"] {
            assert!(all.contains(notice), "{notice}");
        }
    }

    /// After a change of Cargo.lock, run `python -I assets/collect-licenses.py`.
    #[test]
    fn the_libraries_are_those_of_the_lock_file() {
        let mut locked = HashSet::new();
        let mut name = "";
        for line in include_str!("../Cargo.lock").lines() {
            if let Some(n) = line.strip_prefix("name = ") {
                name = n.trim_matches('"');
            } else if let Some(v) = line.strip_prefix("version = \"") {
                locked.insert(format!("{name} {}", v.trim_matches('"')));
            }
        }
        // Below each rule stand the names, then an empty line and the text.
        let libraries = PARTS[3].1.replace("\r\n", "\n");
        let rule = format!("\n{}\n\n", "-".repeat(70));
        let blocks = libraries.split(&rule);
        let listed: HashSet<String> = blocks
            .skip(1)
            .flat_map(|b| b.lines().take_while(|l| !l.is_empty()))
            .map(|l| l.split(" (").next().unwrap().to_owned())
            .collect();
        assert!(listed.len() > 100, "{}", listed.len());
        for direct in ["eframe", "symphonia", "cpal", "ureq", "winreg"] {
            assert!(listed.iter().any(|l| l.starts_with(&format!("{direct} "))), "{direct}");
        }
        let old: Vec<_> = listed.difference(&locked).collect();
        assert!(old.is_empty(), "not in Cargo.lock: {old:?}");
    }
}
