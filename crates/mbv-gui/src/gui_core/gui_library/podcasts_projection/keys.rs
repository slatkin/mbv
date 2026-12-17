//! The Podcasts destination's row keys (change `podcasts-grouped-tree-view`
//! design D3; change `library-summary-panel` design D4): one stable string for
//! each show band, one for each episode row under its band, and one for each
//! episode on the summary panel's `Recent` card.
//!
//! A band's key names the show it opens, so the resolver reads an
//! `OpenCollection` key back to the show whose episodes the band reveals — and
//! the open seed the frame carries is the same string. An episode row's key is
//! branch-scoped — the surface it paints on, then the episode's canonical
//! [`super::GuiPodcastEpisodeId::encode`] — so the same episode listed on the
//! `Recent` card and under its show is two rows, and a press names the row it
//! landed on.

use super::GuiPodcastEpisodeId;

/// The prefix a show band's key carries, before the show's `library_item_id`.
const SHOW_GROUP: &str = "podcast-group:show:";

/// The prefix a show band's episode rows carry, before the show id.
const SHOW_EPISODE: &str = "podcast-show:";

/// The prefix the summary panel's `Recent` episode rows carry.
const RECENT_EPISODE: &str = "podcast-recent:";

/// The row key of the band that opens the show `show_id`.
#[must_use]
pub(in crate::gui_core::gui_library) fn group_row(show_id: &str) -> String {
    format!("{SHOW_GROUP}{show_id}")
}

/// The show whose band row key `row` opens. `None` for a row that is no band.
#[must_use]
pub(in crate::gui_core::gui_library) fn group_of(row: &str) -> Option<&str> {
    row.strip_prefix(SHOW_GROUP)
}

/// The row key of one episode under the band of the show `show_id`.
#[must_use]
pub(in crate::gui_core::gui_library) fn show_episode(show_id: &str, encoded: &str) -> String {
    format!("{SHOW_EPISODE}{show_id}:{encoded}")
}

/// The row key of one episode on the summary panel's `Recent` card.
#[must_use]
pub(in crate::gui_core::gui_library) fn recent_episode(encoded: &str) -> String {
    format!("{RECENT_EPISODE}{encoded}")
}

/// The episode identity a row key carries: the canonical
/// [`GuiPodcastEpisodeId::encode`] string the row was keyed with, which names
/// the episode the row paints, on the `Recent` card or under a show band.
/// `None` for a band, and for an episode key no mint of this module wrote.
///
/// A show row names its show twice — once bare and once inside the encoded
/// identity's length prefix — so the split merges only where those two agree,
/// and an id that holds a `:` still reads back to itself.
#[must_use]
pub(in crate::gui_core::gui_library) fn episode_of(row: &str) -> Option<&str> {
    if let Some(encoded) = row.strip_prefix(RECENT_EPISODE) {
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
