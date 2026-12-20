//! A Movies library's launch entries (change `movies-grouped-tree-view` design
//! D7): the one section its grouped tree has open, saved under the launch
//! file's `Movies` collection target beside an aggregate destination's
//! `Libraries` entry.
//!
//! The open section restores as the Shows tree's does: its one `group_ids` key
//! names the section, no key means every section is closed, and a section the
//! session already holds wins. The destination's view mode lives in the
//! launch file's `view_modes` (`launch/view_modes.rs`).

use mbv_config::{GuiDestinationCollections, GuiLaunchCollectionTarget};

use super::GuiCore;
use super::destinations::{destination_identity, presented_destinations};
use super::summary::names_moved_summary_band;
use crate::gui_core::gui_library::movies_projection::{GuiMoviesSection, is_movies_library};
use crate::gui_core::gui_library::tabs::GuiDestinationKind;

impl GuiCore {
    /// The open section of each Movies destination the session holds one for.
    pub(super) fn gui_launch_movies_entries(&self) -> Vec<GuiDestinationCollections> {
        presented_destinations(&self.app)
            .into_iter()
            .filter_map(|kind| {
                let GuiDestinationKind::Library { lib_idx } = kind else {
                    return None;
                };
                if !is_movies_library(&self.app, lib_idx) {
                    return None;
                }
                let section = (*self.gui.movies_open_sections.get(&lib_idx)?)?;
                Some(GuiDestinationCollections {
                    destination: destination_identity(&self.app, kind)?,
                    target: GuiLaunchCollectionTarget::Movies,
                    group_ids: vec![section.key()],
                    order: None,
                    picks: Vec::new(),
                })
            })
            .collect()
    }

    /// Apply one saved Movies entry: its one key is the section to open, and no
    /// key means the user closed every section. A section the session already
    /// holds wins, a library that is no Movies library installs nothing, and an
    /// entry naming a band the summary panel paints now opens every section
    /// closed (change `library-summary-panel` design D6).
    pub(super) fn restore_gui_launch_movies_entry(
        &mut self,
        lib_idx: usize,
        entry: &GuiDestinationCollections,
    ) {
        if !is_movies_library(&self.app, lib_idx) {
            return;
        }
        let section = if names_moved_summary_band(entry) {
            None
        } else {
            entry
                .group_ids
                .first()
                .and_then(|key| GuiMoviesSection::from_key(key))
        };
        self.gui
            .movies_open_sections
            .entry(lib_idx)
            .or_insert(section);
    }
}
