//! The Shows destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the section tree as one [`GuiListFrame`], the
//! selected series' or episode's Hero as one [`GuiHeroFrame`], and the summary
//! panel above the tree (change `library-summary-panel` design D4) as one
//! [`GuiSummaryFrame`]. The window paints these frames and sends a `GuiListAct`,
//! a `GuiHeroAct`, or a `GuiSummaryAct` back (design D7); the core resolves each
//! act to the command the destination runs.
//!
//! The tree frame holds every series row the projection carries. The window's
//! open nodes and its filter text pick the rows it paints (design D11), so the
//! frame carries no filtered subset. Its one open seed names the section that
//! opens first. A season whose episode load has not landed carries no child row
//! and counts as expandable, so its open asks the core for the load.

mod hero;
mod list;
mod rows;
mod summary;

use crate::bridge::frame::library::GuiLibrarySection;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_library::list_notice::NoticeTexts;

/// The choice id the header's member selector carries (change
/// `aggregate-libraries` design D4): the `Choose` act names it, and the core
/// resolves it to the member toggle or All.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift.
pub(super) const HERO_PLAY: &str = "play";
pub(super) const HERO_SHUFFLE: &str = "shuffle";
pub(super) const HERO_ENQUEUE: &str = "enqueue";

/// The episode Hero's actions, in paint order (design D5): the stable id the
/// core resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The series Hero's actions, in paint order: a series holds many episodes, so
/// it adds Shuffle between Play and Enqueue.
const WORKSPACE_HERO_ACTIONS: [(&str, &str); 3] = [
    (HERO_PLAY, "Play"),
    (HERO_SHUFFLE, "Shuffle"),
    (HERO_ENQUEUE, "Enqueue"),
];

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The words the list paints: the load line alone. The projection carries no
/// failure and no empty fact, so the shared notice's other two words never
/// paint.
const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: "",
    empty: "",
};

/// The Shows destination's section frames (design D6, D5): the section tree, the
/// selected series' or episode's Hero, and the summary panel above the tree. The
/// section's chrome is the Library's, not one destination's, so the caller fills
/// it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> GuiLibrarySection {
    let projection = core.gui_shows_projection(lib_idx);
    GuiLibrarySection {
        list: list::list_frame(lib_idx, &projection, label),
        hero: hero::hero_frame(&projection),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        summary: summary::frame(core, lib_idx, &projection),
        reveal_panel: 0,
        searchable_services: Vec::new(),
        search_reset_epoch: 0,
        find_clear_filter_id: 0,
        rail_pins: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
