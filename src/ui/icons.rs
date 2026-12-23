//! The bundled Phosphor Regular icons (@phosphor-icons/web 2.1.2, MIT license; see
//! assets/PHOSPHOR-LICENSE.txt). Each constant is the icon's code point in the subset
//! font that `theme::apply` installs; icons are therefore plain text and take the
//! color of the text around them.
//!
//! To add an icon: take its code point from the package's `style.css`, give it a
//! constant here and rebuild the subset with `assets/subset-fonts.py`, which reads the
//! code points from this file and says which files it needs.

pub const TO_START: &str = "\u{E5A4}"; // skip-back
pub const PLAY: &str = "\u{E3D0}"; // play
pub const PAUSE: &str = "\u{E39E}"; // pause
pub const UNDO: &str = "\u{E08A}"; // arrow-u-up-left
pub const REDO_STEP: &str = "\u{E08C}"; // arrow-u-up-right
pub const SETTINGS: &str = "\u{E272}"; // gear-six
pub const CHEVRON_DOWN: &str = "\u{E136}"; // caret-down
pub const CHEVRON_RIGHT: &str = "\u{E13A}"; // caret-right
pub const CLOSE: &str = "\u{E4F6}"; // x
#[allow(dead_code)] // In the redesign's icon set; a later task of it places it.
pub const CHECK: &str = "\u{E182}"; // check
pub const SPLIT: &str = "\u{EAE0}"; // scissors
#[allow(dead_code)] // In the redesign's icon set; a later task of it places it.
pub const REPAIR: &str = "\u{E0B2}"; // bandaids
pub const TAGS: &str = "\u{E478}"; // tag
pub const INFO: &str = "\u{E2CE}"; // info
#[allow(dead_code)] // In the redesign's icon set; a later task of it places it.
pub const POWER: &str = "\u{E3DA}"; // power
pub const OPEN: &str = "\u{E256}"; // folder-open
pub const LISTEN: &str = "\u{E2A6}"; // headphones
#[allow(dead_code)] // In the redesign's icon set; a later task of it places it.
pub const FRAME: &str = "\u{E626}"; // frame-corners
#[allow(dead_code)] // In the redesign's icon set; a later task of it places it.
pub const ARROWS_SPLIT: &str = "\u{ED3C}"; // arrows-split
pub const JOIN: &str = "\u{ED3E}"; // arrows-merge
pub const ZOOM_OUT: &str = "\u{E30E}"; // magnifying-glass-minus
pub const ZOOM_IN: &str = "\u{E310}"; // magnifying-glass-plus
pub const FIT: &str = "\u{E534}"; // arrows-out-line-horizontal
pub const WARNING: &str = "\u{E4E0}"; // warning
pub const ERROR: &str = "\u{E4E2}"; // warning-circle
#[allow(dead_code)] // In the redesign's icon set; a later task of it places it.
pub const REPEAT: &str = "\u{E3F6}"; // repeat
pub const RESET: &str = "\u{E038}"; // arrow-counter-clockwise

// Only for today's layout, outside the redesign's icon set: remove each one together
// with its last use.
pub const DEMO: &str = "\u{E802}"; // waveform
pub const WAVEFORM: &str = DEMO;
pub const DETECT: &str = "\u{EBB6}"; // scan
pub const VIEW: &str = "\u{E220}"; // eye
pub const LEVEL: &str = "\u{E000}"; // pulse
pub const EXPORT: &str = "\u{E20C}"; // download-simple
pub const FILE_TEXT: &str = "\u{E23A}"; // file-text
pub const SAVE: &str = "\u{E248}"; // floppy-disk
pub const LIST: &str = "\u{E6AA}"; // playlist
pub const DELETE: &str = "\u{E4A6}"; // trash
pub const OK: &str = "\u{E184}"; // check-circle
pub const KEY: &str = "\u{E2D6}"; // key
pub const LINK: &str = "\u{E2E2}"; // link
pub const REDO: &str = "\u{E094}"; // arrows-clockwise
pub const HAND: &str = "\u{E298}"; // hand
pub const INSPECTOR: &str = "\u{EC24}"; // sidebar-simple
pub const PLUS: &str = "\u{E3D4}"; // plus

/// An icon followed by its visible label, as one text.
pub fn label(icon: &str, text: &str) -> String {
    if text.is_empty() { icon.to_owned() } else { format!("{icon}  {text}") }
}
