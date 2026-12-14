//! The row identities of the Shows tree: the top-level section rows, and the
//! rows under them. One series or episode can show under Favourites or Recent
//! and under its letter at the same time, so each place has its own key
//! prefix.

/// One three-letter range (or `#`) of the Shows tree's series sections, in
/// display order: `A-C` through `Y-Z`, with `#` by itself at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GuiShowsLetterGroup {
    Ac,
    Df,
    Gi,
    Jl,
    Mo,
    Pr,
    Su,
    Vx,
    Yz,
    Other,
}

impl GuiShowsLetterGroup {
    /// The group a sort letter (`A`..=`Z`, or `#` / non-ASCII) belongs to.
    #[must_use]
    pub const fn of(letter: char) -> Self {
        match letter.to_ascii_uppercase() {
            'A'..='C' => Self::Ac,
            'D'..='F' => Self::Df,
            'G'..='I' => Self::Gi,
            'J'..='L' => Self::Jl,
            'M'..='O' => Self::Mo,
            'P'..='R' => Self::Pr,
            'S'..='U' => Self::Su,
            'V'..='X' => Self::Vx,
            'Y'..='Z' => Self::Yz,
            _ => Self::Other,
        }
    }

    /// The stable key fragment saved in the launch file and row id.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Ac => "group-a-c",
            Self::Df => "group-d-f",
            Self::Gi => "group-g-i",
            Self::Jl => "group-j-l",
            Self::Mo => "group-m-o",
            Self::Pr => "group-p-r",
            Self::Su => "group-s-u",
            Self::Vx => "group-v-x",
            Self::Yz => "group-y-z",
            Self::Other => "group-other",
        }
    }

    /// Parse a saved group key fragment, or an older single-letter key
    /// (`letter-A`..`letter-Z`, `letter-#`).
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "group-a-c" => Some(Self::Ac),
            "group-d-f" => Some(Self::Df),
            "group-g-i" => Some(Self::Gi),
            "group-j-l" => Some(Self::Jl),
            "group-m-o" => Some(Self::Mo),
            "group-p-r" => Some(Self::Pr),
            "group-s-u" => Some(Self::Su),
            "group-v-x" => Some(Self::Vx),
            "group-y-z" => Some(Self::Yz),
            "group-other" => Some(Self::Other),
            _ => {
                let mut letters = key.strip_prefix(LETTER_PREFIX)?.chars();
                let letter = letters.next()?;
                letters.next().is_none().then(|| Self::of(letter))
            }
        }
    }

    /// The display title painted on the section band.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Ac => "A-C",
            Self::Df => "D-F",
            Self::Gi => "G-I",
            Self::Jl => "J-L",
            Self::Mo => "M-O",
            Self::Pr => "P-R",
            Self::Su => "S-U",
            Self::Vx => "V-X",
            Self::Yz => "Y-Z",
            Self::Other => "#",
        }
    }
}

/// A top-level row of the Shows tree: Recent, Upcoming, Favourites, then one
/// row for each three-letter group (and `#`) that holds a series.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiShowsSection {
    /// The latest episodes. The one section a destination opens by default.
    Recent,
    /// The upcoming premieres.
    Upcoming,
    /// The favourite series and episodes.
    Favourites,
    /// The series of one three-letter group (`A-C`..`Y-Z`) or `#`.
    Group(GuiShowsLetterGroup),
}

const SECTION_PREFIX: &str = "shows-section:";
const LETTER_PREFIX: &str = "letter-";

/// The prefix a series Hero body's season section row key carries (change
/// `shows-hero-season-sections` design D3): the mint and the read share it, so
/// the section's image request names the season the header painted.
const SEASON_SECTION_PREFIX: &str = "shows-season:";
const RECENT_PREFIX: &str = "shows-recent:";
const UPCOMING_PREFIX: &str = "shows-upcoming:";
const FAVOURITE_PREFIX: &str = "shows-fav:";

impl GuiShowsSection {
    /// The stable name the launch file saves.
    #[must_use]
    pub fn key(self) -> String {
        match self {
            Self::Recent => "recent".to_owned(),
            Self::Upcoming => "upcoming".to_owned(),
            Self::Favourites => "favourites".to_owned(),
            Self::Group(group) => group.key().to_owned(),
        }
    }

    /// The section a saved name names, `None` for any other text. Older
    /// single-letter keys (`letter-A`..`letter-Z`, `letter-#`) migrate to their
    /// containing three-letter group.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "recent" => Some(Self::Recent),
            "upcoming" => Some(Self::Upcoming),
            "favourites" => Some(Self::Favourites),
            _ => GuiShowsLetterGroup::from_key(key).map(Self::Group),
        }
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
            Self::Recent => "Recent".to_owned(),
            Self::Upcoming => "Upcoming".to_owned(),
            Self::Favourites => "Favourites".to_owned(),
            Self::Group(group) => group.title().to_owned(),
        }
    }
}

/// Which copy of a series' subtree a row belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShowsBranch {
    /// Under the series' letter.
    Letter,
    /// Under Favourites.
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

/// The row key of a favourite episode directly under Favourites.
#[must_use]
pub(crate) fn favourite_row_id(episode_id: &str) -> String {
    format!("{FAVOURITE_PREFIX}{episode_id}")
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
    /// A Recent row.
    Recent(&'a str),
    /// A favourite episode row.
    FavouriteEpisode(&'a str),
}

/// The pick a row key names. `None` for a section row, an episode leaf under a
/// season, and an Upcoming premiere, which pick nothing.
#[must_use]
pub(crate) fn row_pick(row: &str) -> Option<ShowsPick<'_>> {
    if let Some(id) = row.strip_prefix(RECENT_PREFIX) {
        return Some(ShowsPick::Recent(id));
    }
    if let Some(id) = row.strip_prefix(FAVOURITE_PREFIX) {
        return Some(ShowsPick::FavouriteEpisode(id));
    }
    let rest = row
        .strip_prefix(ShowsBranch::Favourites.prefix())
        .or_else(|| row.strip_prefix(ShowsBranch::Letter.prefix()))?;
    if let Some(id) = rest.strip_prefix("series:") {
        return Some(ShowsPick::Series(id));
    }
    let (series_id, season_id) = rest.strip_prefix("season:")?.split_once(':')?;
    Some(ShowsPick::Season {
        series_id,
        season_id,
    })
}
