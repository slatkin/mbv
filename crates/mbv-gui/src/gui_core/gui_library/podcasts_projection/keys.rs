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
//!
//! [`PodcastRowKey`] and [`PodcastGroupKey`] are those keys as types (change
//! `unify-tree-group-state-and-podcast-keys`, tasks 1.1, 1.2): each mints its
//! own forms and reads every one of them back in one parse, so no caller splits
//! a key on a separator of its own or re-reads the show a row already names.

use std::fmt;
use std::str::FromStr;

use super::GuiPodcastEpisodeId;

/// The prefix a show band's key carries, before the show's `library_item_id`.
const SHOW_GROUP: &str = "podcast-group:show:";

/// The prefix a show band's saved key carries, before the show's
/// `library_item_id`: the `[panel]` entry that reopens the band, whose bytes
/// predate the row keys.
const SHOW_SAVED: &str = "show:";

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

/// One episode row's typed key (change `unify-tree-group-state-and-podcast-keys`,
/// task 1.2): the branch the row paints on and the episode it names, once. The
/// key is the branch's prefix then the episode's canonical
/// [`GuiPodcastEpisodeId::encode`] string — `podcast-show:6:show-aa-old` under
/// its show's band, `podcast-recent:6:show-aa-old` on the summary panel's
/// `Recent` card — so the show id appears once instead of once bare and again
/// inside the encoding, and [`FromStr`] reads the key back in one step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::gui_core::gui_library) enum PodcastRowKey {
    /// One episode row under the band of the show its episode belongs to.
    Show(GuiPodcastEpisodeId),
    /// One episode row on the summary panel's `Recent` card.
    Recent(GuiPodcastEpisodeId),
}

impl fmt::Display for PodcastRowKey {
    /// The row key: the branch's prefix and the episode's one encoding, both
    /// into the formatter's buffer.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (prefix, episode) = match self {
            Self::Show(episode) => (SHOW_EPISODE, episode),
            Self::Recent(episode) => (RECENT_EPISODE, episode),
        };
        f.write_str(prefix)?;
        f.write_str(&GuiPodcastEpisodeId::encode_parts(
            episode.library_item_id(),
            episode.episode_id(),
        ))
    }
}

/// Why a string is no [`PodcastRowKey`]: it names no branch, or what follows
/// the branch is no episode identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::gui_core::gui_library) enum PodcastRowKeyError {
    /// The string carries neither branch prefix.
    UnknownBranch,
    /// The branch's payload is no [`GuiPodcastEpisodeId`] encoding.
    NotAnEpisodeId,
}

impl FromStr for PodcastRowKey {
    type Err = PodcastRowKeyError;

    /// The row key `row` names: the branch's prefix stripped, then the
    /// episode's encoding read once — no separator scan, because the length
    /// prefix already says where the ids split. A string of another form names
    /// no row: a bare encoded id carries no branch, and the doubled show id of
    /// the key this one replaces is no encoding.
    fn from_str(row: &str) -> Result<Self, Self::Err> {
        let (branch, encoded): (fn(GuiPodcastEpisodeId) -> Self, &str) =
            if let Some(encoded) = row.strip_prefix(SHOW_EPISODE) {
                (Self::Show, encoded)
            } else if let Some(encoded) = row.strip_prefix(RECENT_EPISODE) {
                (Self::Recent, encoded)
            } else {
                return Err(PodcastRowKeyError::UnknownBranch);
            };
        GuiPodcastEpisodeId::decode(encoded)
            .map(branch)
            .ok_or(PodcastRowKeyError::NotAnEpisodeId)
    }
}

/// One show band's typed key (change `unify-tree-group-state-and-podcast-keys`,
/// task 1.2): the tree row that opens the show and the saved `[panel]` entry
/// that reopens it, both naming the same band. [`row`](Self::row) and
/// [`saved`](Self::saved) mint the two forms, and [`parse`](Self::parse) reads
/// either back, so a band is one key whatever surface stored it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::gui_core::gui_library) struct PodcastGroupKey(String);

impl PodcastGroupKey {
    /// The band of the show `show_id`.
    #[must_use]
    pub(in crate::gui_core::gui_library) fn new(show_id: String) -> Self {
        Self(show_id)
    }

    /// The show the band opens.
    #[must_use]
    pub(in crate::gui_core::gui_library) fn show_id(&self) -> &str {
        &self.0
    }

    /// The band's tree row key.
    #[must_use]
    pub(in crate::gui_core::gui_library) fn row(&self) -> String {
        format!("{SHOW_GROUP}{}", self.0)
    }

    /// The band's saved key.
    #[must_use]
    pub(in crate::gui_core::gui_library) fn saved(&self) -> String {
        format!("{SHOW_SAVED}{}", self.0)
    }

    /// The band either form in `key` names. `None` for a key of another form —
    /// an episode row carries neither band prefix.
    #[must_use]
    pub(in crate::gui_core::gui_library) fn parse(key: &str) -> Option<Self> {
        let show_id = key
            .strip_prefix(SHOW_GROUP)
            .or_else(|| key.strip_prefix(SHOW_SAVED))?;
        Some(Self(show_id.to_owned()))
    }
}

#[cfg(test)]
mod tests;
