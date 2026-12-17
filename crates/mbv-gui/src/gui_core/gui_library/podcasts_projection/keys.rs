//! The Podcasts tree's row keys (change `podcasts-grouped-tree-view` design
//! D3): one stable string for each band, one for the spacer between the bands
//! and the shows, and one for each episode row under its band.
//!
//! A band's key names the group it opens, so the open seed the frame carries
//! is the same string an `OpenCollection` act will name — the resolver that
//! reads one back to the other is row 4.2's. An episode row's key is
//! branch-scoped — the band it paints under, then the episode's canonical
//! [`super::GuiPodcastEpisodeId::encode`] — so the same episode listed in `Incoming`
//! and under its show is two rows, and a press names the row it landed on.

use crate::gui_core::gui_library::GuiPodcastGroup;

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
        GuiPodcastGroup::Incoming => "podcast-group:incoming".to_owned(),
        GuiPodcastGroup::Show(show_id) => format!("{SHOW_GROUP}{show_id}"),
    }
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
