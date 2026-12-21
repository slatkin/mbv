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
//! They reach the GUI core so that a test builds a row's key from the type, as
//! the production callers do, and never from a literal of its bytes.
//!
//! A row build that already holds an episode's ids mints its key from them
//! alone — [`PodcastRowKey::show_row`], [`PodcastRowKey::recent_row`], and
//! [`PodcastGroupKey::row_of`] (design D5) — through the same writer the typed
//! keys print with, so one format owns every form and a mint clones no id.

use std::fmt;
use std::str::FromStr;

use super::GuiPodcastEpisodeId;
use crate::gui_core::gui_library::tree_group::GroupKey;

/// The prefix a show band's key carries, before the show's `library_item_id`:
/// the band's row key, and the Podcasts tree's saved kind prefix (change
/// `unify-tree-group-state-and-podcast-keys` design D2), so the one codec reads
/// this constant's bytes and no literal is written twice.
pub(in crate::gui_core) const SHOW_GROUP: &str = "podcast-group:show:";

/// The prefix a show band's saved key carries, before the show's
/// `library_item_id`: the `[panel]` entry that reopens the band, whose bytes
/// predate the row keys, and the tree's saved kind prefix.
pub(in crate::gui_core) const SHOW_SAVED: &str = "show:";

/// The prefix a show band's episode rows carry, before the episode's encoding.
const SHOW_EPISODE: &str = "podcast-show:";

/// The prefix the summary panel's `Recent` episode rows carry.
const RECENT_EPISODE: &str = "podcast-recent:";

/// One episode row's typed key (change `unify-tree-group-state-and-podcast-keys`,
/// task 1.2): the branch the row paints on and the episode it names, once. The
/// key is the branch's prefix then the episode's canonical
/// [`GuiPodcastEpisodeId::encode`] string — `podcast-show:6:show-aa-old` under
/// its show's band, `podcast-recent:6:show-aa-old` on the summary panel's
/// `Recent` card — so the show id appears once instead of once bare and again
/// inside the encoding, and [`FromStr`] reads the key back in one step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::gui_core) enum PodcastRowKey {
    /// One episode row under the band of the show its episode belongs to.
    Show(GuiPodcastEpisodeId),
    /// One episode row on the summary panel's `Recent` card.
    Recent(GuiPodcastEpisodeId),
}

impl fmt::Display for PodcastRowKey {
    /// The row key: the branch's prefix and the episode's one encoding, both
    /// into the formatter's buffer through the same writer the borrowed mints
    /// use, so the typed and the borrowed form cannot drift.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (prefix, episode) = match self {
            Self::Show(episode) => (SHOW_EPISODE, episode),
            Self::Recent(episode) => (RECENT_EPISODE, episode),
        };
        Self::write(f, prefix, episode.library_item_id(), episode.episode_id())
    }
}

/// Why a string is no [`PodcastRowKey`]: it names no branch, or what follows
/// the branch is no episode identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::gui_core) enum PodcastRowKeyError {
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

impl PodcastRowKey {
    /// The episode the row names, on either branch: the subject every act on
    /// the row addresses, which the branch does not change.
    #[must_use]
    pub(in crate::gui_core) fn episode(&self) -> &GuiPodcastEpisodeId {
        match self {
            Self::Show(episode) | Self::Recent(episode) => episode,
        }
    }

    /// One episode row's key under its show's band, from the two ids alone: the
    /// row build that already holds the episode's ids clones neither of them
    /// into a [`GuiPodcastEpisodeId`] first.
    #[must_use]
    pub(in crate::gui_core) fn show_row(show_id: &str, episode_id: &str) -> String {
        Self::mint(SHOW_EPISODE, show_id, episode_id)
    }

    /// One episode row's key on the summary panel's `Recent` card, from the two
    /// ids alone.
    #[must_use]
    pub(in crate::gui_core) fn recent_row(show_id: &str, episode_id: &str) -> String {
        Self::mint(RECENT_EPISODE, show_id, episode_id)
    }

    /// A row key's one writer: the branch's prefix, then the episode's encoding
    /// as [`GuiPodcastEpisodeId`] writes it. [`Display`] and the borrowed mints
    /// both write through it, so one format owns the bytes.
    fn write(
        row: &mut impl fmt::Write,
        prefix: &str,
        show_id: &str,
        episode_id: &str,
    ) -> fmt::Result {
        row.write_str(prefix)?;
        GuiPodcastEpisodeId::write_parts(row, show_id, episode_id)
    }

    /// [`write`](Self::write)'s bytes in one buffer sized for them.
    fn mint(prefix: &str, show_id: &str, episode_id: &str) -> String {
        let mut row = String::with_capacity(
            prefix.len() + GuiPodcastEpisodeId::parts_len(show_id, episode_id),
        );
        // Writing into a `String` cannot fail.
        let _ = Self::write(&mut row, prefix, show_id, episode_id);
        row
    }
}

/// One show band's typed key (change `unify-tree-group-state-and-podcast-keys`,
/// task 1.2): the tree row that opens the show and the saved `[panel]` entry
/// that reopens it, both naming the same band. [`row`](Self::row) mints the row
/// form, the shared group codec mints the saved one from the same two prefixes,
/// and [`parse`](Self::parse) reads either back, so a band is one key whatever
/// surface stored it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::gui_core) struct PodcastGroupKey(String);

impl PodcastGroupKey {
    /// The band of the show `show_id`.
    #[must_use]
    pub(in crate::gui_core) fn new(show_id: String) -> Self {
        Self(show_id)
    }

    /// The show the band opens.
    #[must_use]
    pub(in crate::gui_core) fn show_id(&self) -> &str {
        &self.0
    }

    /// The band's tree row key.
    #[must_use]
    pub(in crate::gui_core) fn row(&self) -> String {
        Self::row_of(&self.0)
    }

    /// The tree row key of the show `show_id`, from the id alone: the row build
    /// that already holds the show's id clones no key type to mint it.
    #[must_use]
    pub(in crate::gui_core) fn row_of(show_id: &str) -> String {
        let mut row = String::with_capacity(SHOW_GROUP.len() + show_id.len());
        row.push_str(SHOW_GROUP);
        row.push_str(show_id);
        row
    }

    /// The band either form in `key` names. `None` for a key of another form —
    /// an episode row carries neither band prefix.
    #[must_use]
    pub(in crate::gui_core) fn parse(key: &str) -> Option<Self> {
        let show_id = key
            .strip_prefix(SHOW_GROUP)
            .or_else(|| key.strip_prefix(SHOW_SAVED))?;
        Some(Self(show_id.to_owned()))
    }
}

impl GroupKey for PodcastGroupKey {
    /// The show the band opens: the id both of the band's forms carry.
    fn id(&self) -> &str {
        self.show_id()
    }

    fn from_id(id: String) -> Self {
        Self::new(id)
    }
}

#[cfg(test)]
mod tests;
