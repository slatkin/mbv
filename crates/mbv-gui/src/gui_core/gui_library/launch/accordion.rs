//! A letter-group tree's launch entries (change
//! `share-tree-accordion-and-view-modes` design D4): the one section the Shows
//! and Movies trees have open, saved under the launch file's `Shows` or
//! `Movies` collection target beside the dropdown entry an aggregate
//! destination also holds.
//!
//! The two trees differ only in the store that holds their open sections, the
//! target they save under, and the destination kind that carries their library.
//! The save walks the presented destinations in catalog order, and the restore
//! seeds the section a saved entry names, unless the summary panel paints that
//! band now or the session already holds a section.

use mbv_client_core::App;
use mbv_config::{GuiDestinationCollections, GuiLaunchCollectionTarget};

use super::destinations::destination_identity;
use super::summary::names_moved_summary_band;
use crate::gui_core::gui_library::movies_projection::is_movies_library;
use crate::gui_core::gui_library::tabs::GuiDestinationKind;
use crate::gui_core::gui_library::tree_accordion::{
    AccordionTree, GuiOpenSections, GuiTreeSection,
};

/// The library index the Shows tree serves for `kind`.
#[must_use]
pub(super) fn shows_lib_idx(_app: &App, kind: GuiDestinationKind) -> Option<usize> {
    match kind {
        GuiDestinationKind::Shows { lib_idx } => Some(lib_idx),
        _ => None,
    }
}

/// The library index the Movies tree serves for `kind`: an Emby library the
/// Movies projection paints, so no other library's tree restores or saves
/// through this one.
#[must_use]
pub(super) fn movies_lib_idx(app: &App, kind: GuiDestinationKind) -> Option<usize> {
    match kind {
        GuiDestinationKind::Library { lib_idx } if is_movies_library(app, lib_idx) => Some(lib_idx),
        _ => None,
    }
}

/// The open section of each destination the tree `T` serves, under `target`
/// (design D4): one entry per destination the session holds a section for, in
/// catalog order — the saved file's order, never the store's — so a destination
/// the session never opened saves nothing and opens every section closed. The
/// caller hands it the presented destinations it read once, and a store that
/// holds no open section walks none of them.
#[must_use]
pub(super) fn accordion_entries<T: AccordionTree>(
    app: &App,
    presented: &[GuiDestinationKind],
    store: &GuiOpenSections<T>,
    target: GuiLaunchCollectionTarget,
    lib_of: fn(&App, GuiDestinationKind) -> Option<usize>,
) -> Vec<GuiDestinationCollections> {
    if !store.has_open() {
        return Vec::new();
    }
    presented
        .iter()
        .copied()
        .filter_map(|kind| {
            let section = store.open(lib_of(app, kind)?)?;
            Some(GuiDestinationCollections {
                destination: destination_identity(app, kind)?,
                target,
                group_ids: vec![section.key()],
                order: None,
                picks: Vec::new(),
            })
        })
        .collect()
}

/// Apply one saved tree entry (design D4): its one `group_ids` key names the
/// section to open, and no key means the user closed every section. A section
/// the session already holds wins, and an entry naming a band the summary panel
/// paints now opens every section closed (change `library-summary-panel` design
/// D6).
pub(super) fn restore_accordion_entry<T: AccordionTree>(
    store: &mut GuiOpenSections<T>,
    lib_idx: usize,
    entry: &GuiDestinationCollections,
) {
    let section = if names_moved_summary_band(entry) {
        None
    } else {
        entry
            .group_ids
            .first()
            .and_then(|key| GuiTreeSection::from_key(key))
    };
    store.seed(lib_idx, section);
}
