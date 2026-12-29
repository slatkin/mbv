//! Which presented destination a saved launch identity names (add-gui-library-
//! panel design D9; change `add-filesystem-service`, design D4): the one
//! resolution the destination identity, the collection sets, and the picks
//! read, so a saved identity never opens a destination the presented set does
//! not hold.

use mbv_config::TabIdentity;
use mbv_queue::ServiceKind;
use mbv_ui_model::tab_selection::TabSelection;

use super::super::tabs::{GuiDestinationKind, MusicDestination};
use super::GuiCore;
use super::destinations::{destination_identity, presented_destinations};
use crate::gui_core::gui_library::aggregate;

/// A saved destination's resolution inside the launch restore (design D9).
pub(crate) enum LaunchDestination {
    /// The presented destination to open.
    Open(GuiDestinationKind),
    /// A catalog can still land: the caller retries.
    Pending,
    /// The settled presented set holds no such destination.
    Unmatched,
}

impl GuiCore {
    /// The presented destination a saved collection entry names (design D9),
    /// or why none resolves: the presented destination whose identity matches,
    /// never a substitute for one the presented set does not hold, because
    /// every destination the GUI serves is presented now.
    ///
    /// The restore waits only while a catalog can still land: the saved
    /// identity's own Service still connecting, or no destination presented at
    /// all. Once a destination is presented and the saved identity's Service
    /// has settled, an identity the presented set does not hold is gone, and
    /// the caller finishes the restore rather than waiting for it.
    pub(super) fn launch_destination(&self, destination: &TabIdentity) -> LaunchDestination {
        let saved = match destination {
            TabIdentity::ServiceLibrary { kind, library_id } => Some((*kind, library_id.as_str())),
            // OPDS Books names no Service library and no item of one — one
            // catalog is configured per file (change `add-opds-ebook-reader`,
            // design D3) — so it resolves through the presented set's own
            // identities below, as Home and Feeds do.
            TabIdentity::Home | TabIdentity::Feeds | TabIdentity::OpdsBooks => None,
        };
        // A saved Service library whose Service can still publish its catalog
        // waits, so a startup that has not finished is never read as a library
        // the catalog lost.
        if saved.is_some_and(|(kind, _)| self.launch_catalog_pending(kind)) {
            return LaunchDestination::Pending;
        }
        let presented = presented_destinations(&self.app);
        // Nothing is presented yet: no catalog has landed, so the restore
        // waits for one, and the window stays interactive meanwhile.
        if presented.is_empty() {
            return LaunchDestination::Pending;
        }
        // The Feeds destination names no library: the saved identity matches
        // the presented kind or nothing, and the subscriptions land with the
        // config, so its Service is never pending.
        if *destination == TabIdentity::Feeds {
            return presented
                .iter()
                .copied()
                .find(|kind| matches!(kind, GuiDestinationKind::Feeds))
                .map_or(LaunchDestination::Unmatched, LaunchDestination::Open);
        }
        // A Subsonic Music folder resolves through the folder-id rule, so a
        // stored folder the server no longer lists restores nothing
        // (change `add-subsonic-service`, design D13; spec
        // `subsonic-music-library` *A stored folder is gone*).
        if let Some((ServiceKind::Subsonic, library_id)) = saved {
            let listed = self.app.subsonic_music_folder_ids();
            let folder = TabSelection::from_subsonic_folder_id(library_id, &listed);
            let matched = folder
                .library_index(ServiceKind::Subsonic)
                .and_then(|index| {
                    let lead = aggregate::music_destination_of(
                        &self.app,
                        MusicDestination::subsonic(index),
                    );
                    presented.iter().copied().find(|kind| {
                        matches!(
                            kind,
                            GuiDestinationKind::Music { dest } if *dest == lead
                        )
                    })
                });
            return matched.map_or(LaunchDestination::Unmatched, LaunchDestination::Open);
        }
        // A Filesystem folder resolves through its folder-path rule, so a stored
        // folder the list no longer holds, or one that can no longer be read,
        // restores nothing and the start keeps Home (change
        // `add-filesystem-service`, design D4; spec `filesystem-music-library`
        // *A stored folder is gone*).
        if let Some((ServiceKind::Filesystem, folder)) = saved {
            let listed = self.app.filesystem_music_folder_paths();
            let folder = TabSelection::from_filesystem_folder_path(folder, &listed);
            let matched = folder
                .library_index(ServiceKind::Filesystem)
                .map(|index| {
                    aggregate::music_destination_of(&self.app, MusicDestination::filesystem(index))
                })
                .and_then(|lead| {
                    presented.iter().copied().find(
                        |kind| matches!(kind, GuiDestinationKind::Music { dest } if *dest == lead),
                    )
                });
            return matched.map_or(LaunchDestination::Unmatched, LaunchDestination::Open);
        }
        let matched = presented
            .iter()
            .copied()
            .find(|kind| destination_identity(&self.app, *kind).as_ref() == Some(destination));
        matched.map_or(LaunchDestination::Unmatched, LaunchDestination::Open)
    }
}
