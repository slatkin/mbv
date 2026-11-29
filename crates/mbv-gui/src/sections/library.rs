//! The Library's one gated pass (design D6 and D7 of `gui-component-architecture`,
//! replacing the `libraryList`, `libraryDetail`, and `library` split of
//! `gui-change-driven-sections` design D8): the neutral section the core mints
//! from the active destination's projection, and the right-click item menu.
//!
//! The active destination's load pass runs inside the section's build, so a
//! build starts the loads its frames wait on (design D12 of
//! add-gui-library-panel; gui-one-destination-ensure design D2). The ledger
//! compares each section on its own.

use crate::bridge::frame::library::{GuiLibraryRowMenuFrame, GuiLibrarySection};
use crate::gui_core::GuiCore;

/// The Library sections one gated pass builds: the neutral Library section and
/// the row menu. Both are `None` while no presented destination is active.
#[derive(Debug, Default)]
pub(crate) struct LibraryPass {
    /// The neutral Library section's value: the shown destination's list and
    /// Hero frames, the destination tabs, and the Status bar's location.
    pub(crate) neutral: Option<GuiLibrarySection>,
    /// The `rowMenu` section's value.
    pub(crate) row_menu: Option<GuiLibraryRowMenuFrame>,
}

/// The Library sections of the active destination: the neutral section with the
/// destination's list and Hero, and the right-click menu. Both are `None` while
/// no presented destination is active.
pub(crate) fn build(core: &mut GuiCore) -> LibraryPass {
    let neutral = core.gui_library_section();
    // The refresh busy fact is read after the section: the load pass the build
    // ran may have started the refresh's own loads.
    let refreshing = core.gui_destination_refreshing();
    // The right-click item menu is the Library's, not one destination's (design
    // D8, D15): a row of any destination opens it.
    let row_menu = core.gui_library_row_menu();
    LibraryPass {
        neutral: with_refreshing(neutral, refreshing),
        row_menu: row_menu.as_ref().map(GuiLibraryRowMenuFrame::from),
    }
}

/// The neutral Library section with the refresh busy fact in its list's header
/// (gui-list-header-buttons design D7): the mounted list spins its refresh glyph
/// on the same value the old painters read. The section is `None` while no
/// presented destination is active.
fn with_refreshing(
    neutral: Option<GuiLibrarySection>,
    refreshing: bool,
) -> Option<GuiLibrarySection> {
    neutral.map(|mut section| {
        let refresh = section.list.header.refresh;
        section.list.header.refresh = refresh.with_refreshing(refreshing);
        section
    })
}

/// The Library section's revision and the shape it paints, logged when the
/// revision changes (the GUI log names the list's shape, its size, and whether
/// a Hero paints, so an empty list is visible in a live session).
pub(crate) fn log_built(revision: u64, section: Option<&GuiLibrarySection>) {
    let (shape, rows, hero) = section.map_or((None, 0, false), |section| {
        (
            Some(section.list.shape),
            section.list.rows.len(),
            section.hero.is_some(),
        )
    });
    tracing::info!(
        name: "gui_library.content.built",
        target: "gui_library",
        revision,
        shape = ?shape,
        rows,
        hero,
        "the Library section changed"
    );
}
