//! The bar that tells what became of the saved cuts of the side.

use crate::saved::SavedCuts;

/// Which bar shows. Another side replaces it.
pub(super) enum CutBar {
    /// The side has saved cuts. Text and button follow `SlicerApp::from_saved`.
    Swap(SavedCuts),
    /// No saved list fits the side.
    Misfit,
    /// No saved list can be read.
    Unreadable,
}
