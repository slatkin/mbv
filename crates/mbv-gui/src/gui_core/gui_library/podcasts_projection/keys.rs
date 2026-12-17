//! The Podcasts tree's row keys (change `podcasts-grouped-tree-view` design
//! D3): one stable string for each band, one for the spacer between the bands
//! and the shows, and one for each episode row under its band.
//!
//! A band's key names the group it opens, so the resolver reads an
//! `OpenCollection` key back to the group it opens — and the open seed the
//! frame carries is the same string. An episode row's key is branch-scoped —
//! the band it paints under, then the episode's canonical
//! [`super::GuiPodcastEpisodeId::encode`] — so the same episode listed in `Incoming`
//! and under its show is two rows, and a press names the row it landed on.

use super::GuiPodcastEpisodeId;
use crate::gui_core::gui_library::GuiPodcastGroup;

/// The row key of the band that opens `Incoming`.
pub(in crate::gui_core::gui_library) const INCOMING_GROUP: &str = "podcast-group:incoming";

/// The key of the spacer between the `Incoming` band and the show bands.
const SPACER: &str = "podcast-spacer:shows";

/// The prefix a show band's key carries, before the show's `library_item_id`.
const SHOW_GROUP: &str = "podcast-group:show:";

/// The prefix `Incoming`'s episode rows carry.
const INCOMING_EPISODE: &str = "podcast-incoming:";

/// The prefix a show band's episode rows carry, before the show id.
const SHOW_EPISODE: &str = "podcast-show:";

/// The row key of the band that opens `group`.
#[must_use]
pub(in crate::gui_core::gui_library) fn group_row(group: &GuiPodcastGroup) -> String {
    match group {
        GuiPodcastGroup::Incoming => INCOMING_GROUP.to_owned(),
        GuiPodcastGroup::Show(show_id) => format!("{SHOW_GROUP}{show_id}"),
    }
}

/// The group a band row key opens. `None` for a row that is no band.
#[must_use]
pub(in crate::gui_core::gui_library) fn group_of(row: &str) -> Option<GuiPodcastGroup> {
    if row == INCOMING_GROUP {
        return Some(GuiPodcastGroup::Incoming);
    }
    row.strip_prefix(SHOW_GROUP)
        .map(|show_id| GuiPodcastGroup::Show(show_id.to_owned()))
}

/// The spacer's key.
#[must_use]
pub(in crate::gui_core::gui_library) fn spacer() -> String {
    SPACER.to_owned()
}

/// The row key of one episode under the `Incoming` band.
#[must_use]
pub(in crate::gui_core::gui_library) fn incoming_episode(encoded: &str) -> String {
    format!("{INCOMING_EPISODE}{encoded}")
}

/// The row key of one episode under the band of the show `show_id`.
#[must_use]
pub(in crate::gui_core::gui_library) fn show_episode(show_id: &str, encoded: &str) -> String {
    format!("{SHOW_EPISODE}{show_id}:{encoded}")
}

/// The episode identity a row key carries: the canonical
/// [`GuiPodcastEpisodeId::encode`] string the row was keyed with, which names
/// the episode the row paints. `None` for a band, a spacer, and an episode key
/// no mint of this module wrote.
///
/// A show row names its show twice — once bare and once inside the encoded
/// identity's length prefix — so the split merges only where those two agree,
/// and an id that holds a `:` still reads back to itself.
#[must_use]
pub(in crate::gui_core::gui_library) fn episode_of(row: &str) -> Option<&str> {
    if let Some(encoded) = row.strip_prefix(INCOMING_EPISODE) {
        return GuiPodcastEpisodeId::decode(encoded).map(|_| encoded);
    }
    let rest = row.strip_prefix(SHOW_EPISODE)?;
    rest.match_indices(':').find_map(|(at, _)| {
        let (show_id, encoded) = (&rest[..at], &rest[at + 1..]);
        GuiPodcastEpisodeId::decode(encoded)
            .is_some_and(|episode| episode.library_item_id() == show_id)
            .then_some(encoded)
    })
}
