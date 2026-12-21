//! A Podcasts library's launch entry (change `podcasts-grouped-tree-view`
//! design D5; change `library-summary-panel` design D6): the one show band its
//! tree has open, saved under the launch file's `Podcasts` collection target.
//!
//! The tree replaced the library's collection dropdown, so the saved entry keeps
//! the dropdown entry's shape: its one `group_ids` key names the open show band
//! ([`PodcastGroupKey::saved`]), and no key means every band is closed, which is
//! how the tree opens. A restore is a user's open, so it runs the tree's own
//! open ([`open_podcast_group`]) and the band's content loads from there (design
//! D4).
//!
//! A restore reads only the key this build writes (change
//! `unify-tree-group-state-and-podcast-keys` design D3): every other form — the
//! retired `incoming` band the summary panel's `Recent` tab supersedes (design
//! D6), the single raw show id an older build saved as the dropdown's checked
//! show, and a several-show set — opens no band, so the tree restores
//! all-closed. The summary panel paints its stream above the tree on every
//! start, whatever the entry says.
//!
//! A saved show id names a show the landed catalog must still list, so the
//! restore retries while that catalog can still arrive (design D5, Risks): a
//! start that restores before the show list lands never reads a saved show as
//! gone.

use mbv_client_core::App;
use mbv_config::{GuiDestinationCollections, GuiLaunchCollectionTarget, TabIdentity};

use super::GuiCore;
use crate::gui_core::gui_library::podcasts::{open_group, open_podcast_group};
use crate::gui_core::gui_library::podcasts_projection::keys::PodcastGroupKey;

impl GuiCore {
    /// One Podcasts library's saved entry: the show band its tree has open, and
    /// no entry while every band is closed, which is how the library opens
    /// (design D5).
    pub(super) fn gui_launch_podcasts_entry(
        &self,
        lib_idx: usize,
        destination: TabIdentity,
    ) -> Option<GuiDestinationCollections> {
        let show_id = open_group(&self.gui, lib_idx)?;
        Some(GuiDestinationCollections {
            destination,
            target: GuiLaunchCollectionTarget::Podcasts,
            group_ids: vec![PodcastGroupKey::new(show_id.clone()).saved()],
            order: None,
            picks: Vec::new(),
        })
    }

    /// Apply one saved Podcasts entry to the library it resolved to (design D5,
    /// D6): a saved show key opens its band, and a saved set that names no show
    /// — the retired `incoming`, an older build's raw show id, several shows, or
    /// no key at all — leaves every band closed. The user's own open wins, as it
    /// does for every dropdown. Returns `false` while the show catalog can still
    /// land, so the caller retries rather than reading a saved show as gone.
    pub(super) fn restore_gui_launch_podcasts_entry(
        &mut self,
        lib_idx: usize,
        entry: &GuiDestinationCollections,
    ) -> bool {
        if self.gui.podcast_open_groups.contains_key(&lib_idx) {
            // The session already opened or closed this tree's groups: the
            // restore never clobbers a choice the user made.
            return true;
        }
        let show_id = match saved_show(&entry.group_ids) {
            Some(show_id) => {
                if show_catalog_pending(&self.app, lib_idx) {
                    return false;
                }
                show_listed(&self.app, lib_idx, &show_id).then_some(show_id)
            }
            None => None,
        };
        if let Some(show_id) = show_id {
            // The restore is a user's open, so it runs the tree's own open and
            // the band's content loads from there (design D4).
            open_podcast_group(&mut self.app, &mut self.gui, lib_idx, Some(show_id));
        }
        true
    }
}

/// The show band `keys` names (design D5, D6; change
/// `unify-tree-group-state-and-podcast-keys` task 1.4): the one saved key
/// [`PodcastGroupKey`] reads back, which is the only form this build writes.
/// `None` for every entry that opens no band — no key, several keys, and a key
/// of a form this build does not write, the retired `incoming` and an older
/// build's raw show id included — which restores the tree all-closed.
fn saved_show(keys: &[String]) -> Option<String> {
    match keys {
        [key] => PodcastGroupKey::parse(key).map(|band| band.show_id().to_owned()),
        [..] => None,
    }
}

/// Whether `lib_idx`'s show catalog can still land (design D5, Risks): the list
/// is empty and no failure has settled it, so a saved show id must wait rather
/// than read a catalog that has not arrived as a library that lost the show.
pub(in crate::gui_core::gui_library) fn show_catalog_pending(app: &App, lib_idx: usize) -> bool {
    app.audiobookshelf_browse_state(lib_idx)
        .is_some_and(|state| state.shows.is_empty() && state.error.is_none())
}

/// Whether `lib_idx`'s landed show catalog still lists `show_id` (design D5).
pub(in crate::gui_core::gui_library) fn show_listed(
    app: &App,
    lib_idx: usize,
    show_id: &str,
) -> bool {
    app.audiobookshelf_browse_state(lib_idx)
        .is_some_and(|state| {
            state
                .shows
                .iter()
                .any(|show| show.library_item_id == show_id)
        })
}
