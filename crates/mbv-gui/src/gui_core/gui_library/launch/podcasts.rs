//! A Podcasts library's launch entry (change `podcasts-grouped-tree-view`
//! design D5): the one group its tree has open, saved under the launch file's
//! `Podcasts` collection target.
//!
//! The tree replaced the library's collection dropdown, so the saved entry keeps
//! the dropdown entry's shape: its one `group_ids` key names the open group —
//! `incoming`, or `show:{library_item_id}` — and no key means every group is
//! closed, which is how the tree opens. A restore is a user's open, so it runs
//! the tree's own open ([`open_podcast_group`]) and the group's content loads
//! from there (design D4).
//!
//! A saved show id names a show the landed catalog must still list, so the
//! restore retries while that catalog can still arrive (design D5, Risks): a
//! start that restores before the show list lands never reads a saved show as
//! gone.

use mbv_client_core::App;
use mbv_config::{GuiDestinationCollections, GuiLaunchCollectionTarget, TabIdentity};

use super::GuiCore;
use crate::gui_core::gui_library::GuiPodcastGroup;
use crate::gui_core::gui_library::podcasts::{open_group, open_podcast_group};

/// The key the `Incoming` group saves as its open group.
const INCOMING_KEY: &str = "incoming";

/// The prefix a show's saved key carries, before its `library_item_id`.
const SHOW_KEY: &str = "show:";

impl GuiCore {
    /// One Podcasts library's saved entry: the group its tree has open, and no
    /// entry while every group is closed, which is how the library opens
    /// (design D5).
    pub(super) fn gui_launch_podcasts_entry(
        &self,
        lib_idx: usize,
        destination: TabIdentity,
    ) -> Option<GuiDestinationCollections> {
        let group = open_group(&self.gui, lib_idx)?;
        Some(GuiDestinationCollections {
            destination,
            target: GuiLaunchCollectionTarget::Podcasts,
            group_ids: vec![saved_key(group)],
            order: None,
            picks: Vec::new(),
        })
    }

    /// Apply one saved Podcasts entry to the library it resolved to (design D5):
    /// a saved `incoming` opens that group, a saved show id opens its band, and
    /// a saved set that names no group — the old `All`, or several checked
    /// shows — leaves every group closed. The user's own open wins, as it does
    /// for every dropdown. Returns `false` while the show catalog can still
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
        let group = match saved_group(&entry.group_ids) {
            SavedGroup::Incoming => Some(GuiPodcastGroup::Incoming),
            SavedGroup::Show(show_id) => {
                if show_catalog_pending(&self.app, lib_idx) {
                    return false;
                }
                show_listed(&self.app, lib_idx, &show_id).then_some(GuiPodcastGroup::Show(show_id))
            }
            SavedGroup::Closed => None,
        };
        if let Some(group) = group {
            // The restore is a user's open, so it runs the tree's own open and
            // the group's content loads from there (design D4).
            open_podcast_group(&mut self.app, &mut self.gui, lib_idx, Some(group));
        }
        true
    }
}

/// The group a saved entry names (design D5).
enum SavedGroup {
    /// The library-wide stream.
    Incoming,
    /// One show's band, by its `library_item_id`.
    Show(String),
    /// Every group closed: the old `All`, several checked shows, or no key.
    Closed,
}

/// The group `keys` names (design D5): `incoming`, one `show:{id}`, or the
/// single raw show id an older build saved as the dropdown's checked show.
fn saved_group(keys: &[String]) -> SavedGroup {
    match keys {
        [key] if key == INCOMING_KEY => SavedGroup::Incoming,
        [key] => SavedGroup::Show(key.strip_prefix(SHOW_KEY).unwrap_or(key).to_owned()),
        [_, _, ..] | [] => SavedGroup::Closed,
    }
}

/// The key `group` saves as (design D5).
fn saved_key(group: &GuiPodcastGroup) -> String {
    match group {
        GuiPodcastGroup::Incoming => INCOMING_KEY.to_owned(),
        GuiPodcastGroup::Show(show_id) => format!("{SHOW_KEY}{show_id}"),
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
