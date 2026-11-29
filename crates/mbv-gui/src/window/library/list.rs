//! The Library list's shared row geometry (`add-gui-library-panel` design D7,
//! D12): the row contract every list satisfies, and the one movement clamp
//! every list and the Settings panes share. The window, the scroll offset
//! rules, and the painted rows live at LIST BASE
//! (`crate::window::components::list`).

use crate::window::components::list::viewport::ListMove;

/// The geometry the tree guide reads (`add-gui-library-panel` design D7, D12):
/// the stable id. The Library tree's rows satisfy it, so the guide names a row
/// without reading its model.
pub trait GeometryRow {
    /// The row's stable id.
    fn id(&self) -> &str;
}

/// The index a movement leaves over `count` rows from `at` (design D7, D12):
/// the one clamp every list and the Settings panes share. `page` is the rows a
/// page spans.
#[must_use]
pub fn move_index(count: usize, at: usize, mv: ListMove, page: usize) -> usize {
    let step = page.max(1);
    let to = match mv {
        ListMove::Up => at.saturating_sub(1),
        ListMove::Down => at.saturating_add(1),
        ListMove::PageUp => at.saturating_sub(step),
        ListMove::PageDown => at.saturating_add(step),
        ListMove::Home => 0,
        ListMove::End => count.saturating_sub(1),
    };
    to.min(count.saturating_sub(1))
}
