//! The row identities of the Shows tree and its summary panel: the top-level
//! section rows, and the rows under them. One series or episode can show in the
//! summary panel's Favourites tab or its Recent tab and under its letter at the
//! same time, so each place has its own key prefix.

use super::super::letter_group::GuiLetterGroup;

/// One three-letter range (or `#`) of the Shows tree's series sections: the
/// shared grouping the Movies tree buckets by too (invariant 38).
pub type GuiShowsLetterGroup = GuiLetterGroup;

/// A top-level row of the Shows tree: one row for each three-letter group (and
/// `#`) that holds a series. The Recent, Upcoming, and Favourites categories
/// paint in the summary panel above the tree (change `library-summary-panel`
/// design D4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiShowsSection {
    /// The series of one three-letter group (`A-C`..`Y-Z`) or `#`.
    Group(GuiShowsLetterGroup),
}

const SECTION_PREFIX: &str = "shows-section:";

/// The prefix a series Hero body's season section row key carries (change
/// `shows-hero-season-sections` design D3): the mint and the read share it, so
/// the section's image request names the season the header painted.
const SEASON_SECTION_PREFIX: &str = "shows-season:";
const RECENT_PREFIX: &str = "shows-recent:";
const UPCOMING_PREFIX: &str = "shows-upcoming:";
const FAVOURITE_EPISODE_PREFIX: &str = "shows-fav-ep:";

impl GuiShowsSection {
    /// The stable name the launch file saves.
    #[must_use]
    pub fn key(self) -> String {
        match self {
            Self::Group(group) => group.key().to_owned(),
        }
    }

    /// The section a saved name names, `None` for any other text. Older
    /// single-letter keys (`letter-A`..`letter-Z`, `letter-#`) migrate to their
    /// containing three-letter group, and the categories the summary panel
    /// paints now name no tree section.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        GuiShowsLetterGroup::from_key(key).map(Self::Group)
    }

    /// The section row's own key.
    #[must_use]
    pub fn row_id(self) -> String {
        format!("{SECTION_PREFIX}{}", self.key())
    }

    /// The section a row key names, `None` for a row that is no section.
    #[must_use]
    pub fn from_row_id(row: &str) -> Option<Self> {
        Self::from_key(row.strip_prefix(SECTION_PREFIX)?)
    }

    /// The title the section row paints.
    #[must_use]
    pub fn title(self) -> String {
        match self {
            Self::Group(group) => group.title().to_owned(),
        }
    }
}

/// Which copy of a series' subtree a row belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShowsBranch {
    /// Under the series' letter.
    Letter,
    /// The summary panel's Favourites tab, whose favourite series paint flat.
    Favourites,
}

impl ShowsBranch {
    const fn prefix(self) -> &'static str {
        match self {
            Self::Letter => "shows-",
            Self::Favourites => "shows-fav-",
        }
    }
}

/// The row key of a series node.
#[must_use]
pub(crate) fn series_row_id(branch: ShowsBranch, series_id: &str) -> String {
    format!("{}series:{series_id}", branch.prefix())
}

/// The row key of a season node: the series is part of the key, so two series
/// that share a season id cannot collide.
#[must_use]
pub(crate) fn season_row_id(branch: ShowsBranch, series_id: &str, season_id: &str) -> String {
    format!("{}season:{series_id}:{season_id}", branch.prefix())
}

/// The row key of an episode leaf under a season.
#[must_use]
pub(crate) fn episode_row_id(branch: ShowsBranch, episode_id: &str) -> String {
    format!("{}episode:{episode_id}", branch.prefix())
}

/// The row key of a season section of a series Hero's body (change
/// `shows-hero-season-sections` design D3): the bare season id, because the
/// body shows one series at a time.
#[must_use]
pub(crate) fn season_section_row_id(season_id: &str) -> String {
    format!("{SEASON_SECTION_PREFIX}{season_id}")
}

/// The season a body section row key names (change
/// `shows-hero-season-sections` design D7): the season the section header's own
/// actions run on. `None` for every other row key.
#[must_use]
pub(crate) fn season_section_id(row: &str) -> Option<&str> {
    row.strip_prefix(SEASON_SECTION_PREFIX)
}

/// The row key of an episode under Recent.
#[must_use]
pub(crate) fn recent_row_id(episode_id: &str) -> String {
    format!("{RECENT_PREFIX}{episode_id}")
}

/// The row key of a premiere under Upcoming.
#[must_use]
pub(crate) fn upcoming_row_id(premiere_key: &str) -> String {
    format!("{UPCOMING_PREFIX}{premiere_key}")
}

/// The premiere key an Upcoming row key names. `None` for every other row key.
#[must_use]
pub(crate) fn premiere_key(row: &str) -> Option<&str> {
    row.strip_prefix(UPCOMING_PREFIX)
}

/// The row key of a favourite episode in the summary panel's Favourites tab.
#[must_use]
pub(crate) fn favourite_row_id(episode_id: &str) -> String {
    format!("{FAVOURITE_EPISODE_PREFIX}{episode_id}")
}

/// Whether `row` is the summary panel's flat favourite series card: the
/// Favourites branch's series key, which the letter tree never paints.
#[must_use]
pub(crate) fn is_favourite_series_card(row: &str) -> bool {
    row_pick(row).is_some_and(|pick| match pick {
        ShowsPick::Series(id) => series_row_id(ShowsBranch::Favourites, id) == row,
        ShowsPick::Season { .. }
        | ShowsPick::TreeEpisode(_)
        | ShowsPick::Recent(_)
        | ShowsPick::FavouriteEpisode(_) => false,
    })
}

/// What a press on a row picks for the Hero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShowsPick<'a> {
    /// A series row.
    Series(&'a str),
    /// A season row: its series, with that season shown.
    Season {
        series_id: &'a str,
        season_id: &'a str,
    },
    /// An episode leaf under a season in the tree (focused by Find in Library).
    TreeEpisode(&'a str),
    /// A Recent row.
    Recent(&'a str),
    /// A favourite episode row.
    FavouriteEpisode(&'a str),
}

/// The pick a row key names. `None` for a section row and an Upcoming premiere,
/// which pick nothing.
#[must_use]
pub(crate) fn row_pick(row: &str) -> Option<ShowsPick<'_>> {
    if let Some(id) = row.strip_prefix(RECENT_PREFIX) {
        return Some(ShowsPick::Recent(id));
    }
    if let Some(id) = row.strip_prefix(FAVOURITE_EPISODE_PREFIX) {
        return Some(ShowsPick::FavouriteEpisode(id));
    }
    let rest = row
        .strip_prefix(ShowsBranch::Favourites.prefix())
        .or_else(|| row.strip_prefix(ShowsBranch::Letter.prefix()))?;
    if let Some(id) = rest.strip_prefix("series:") {
        return Some(ShowsPick::Series(id));
    }
    if let Some(id) = rest.strip_prefix("episode:") {
        return Some(ShowsPick::TreeEpisode(id));
    }
    let (series_id, season_id) = rest.strip_prefix("season:")?.split_once(':')?;
    Some(ShowsPick::Season {
        series_id,
        season_id,
    })
}
