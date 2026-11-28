//! The Library sections (add-gui-library-panel design D2, split by
//! `gui-change-driven-sections` design D8): `libraryList` (the destination tabs
//! and the active destination's list part), `libraryDetail` (its detail part:
//! the selection, the Hero, the Workspace, and the playing marks), and
//! `rowMenu` (the right-click item menu). Each section keeps its own revision
//! and is sent only when its value changes. The Hero's artwork rides as the
//! `GuiArtRef` image references the window paints (design D7).
//!
//! A Library list can hold thousands of rows, so the window keeps each section
//! in its own store. The art is part of its section's value, so a landed image
//! bumps that section's revision.

use crate::gui_core::{
    GuiArtShape, GuiLibraryArtwork, GuiLibraryMenuItem, GuiLibraryTab, GuiRowArt, GuiRowMediaKind,
};

use crate::art::{GuiArtRef, PLACEHOLDER_PATH, art_url, card_path};

use super::hero::GuiHeroFrame;
use super::list::{
    GUI_RAIL_LETTERS, GuiLetterFrame, GuiLettersFrame, GuiListFrame, GuiListRowFrame,
    GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowMediaKind as NeutralRowMediaKind,
    GuiRowRole, GuiRowThumbFrame,
};

mod audiobooks;
mod collections;
mod detail;
mod emby;
mod entry_list;
mod favourites;
mod feeds;
mod home;
mod list;
mod music;
mod podcasts;
mod search;
mod shows;

pub use self::audiobooks::resolve as resolve_audiobooks;
pub use self::audiobooks::resolve_hero as resolve_audiobooks_hero;
pub use self::audiobooks::{
    GuiAudiobooksChapterRowFrame, GuiAudiobooksDetail, GuiAudiobooksHeroFrame, GuiAudiobooksList,
    GuiAudiobooksRowFrame, GuiAudiobooksWorkspaceFrame,
};
pub use self::collections::{ALL_KEY, GuiCollectionEntry, GuiCollections, GuiCollectionsFrame};
pub use self::detail::GuiLibraryDetail;
pub use self::emby::resolve as resolve_emby;
pub use self::emby::resolve_hero as resolve_emby_hero;
pub use self::emby::{
    GuiEmbyDetail, GuiEmbyHeroFrame, GuiEmbyList, GuiEmbyRowFrame, GuiEmbyRowKindFrame,
};
pub use self::entry_list::GuiEntryRowFrame;
pub use self::favourites::resolve as resolve_favourites;
pub use self::favourites::resolve_hero as resolve_favourites_hero;
pub use self::favourites::{GuiFavouritesList, GuiFavouritesListContext};
pub use self::feeds::resolve as resolve_feeds;
pub use self::feeds::resolve_hero as resolve_feeds_hero;
pub use self::feeds::{GuiFeedsDetail, GuiFeedsHeroFrame, GuiFeedsList};
pub use self::home::resolve as resolve_home;
pub use self::home::resolve_hero as resolve_home_hero;
pub use self::home::{
    GuiHomeDetail, GuiHomeHeroFrame, GuiHomeItemRowFrame, GuiHomeList, GuiHomeRowFrame,
    GuiHomeRowIdFrame, GuiHomeRowKindFrame, home_row_key,
};
pub use self::list::{GuiDestinationList, GuiLibraryList};
pub use self::music::resolve as resolve_music;
pub use self::music::resolve_hero as resolve_music_hero;
pub use self::music::{
    GuiArtistKey, GuiMusicAlbumFrame, GuiMusicArtistFrame, GuiMusicArtistPageFrame, GuiMusicDetail,
    GuiMusicHeroFrame, GuiMusicHeroSubjectFrame, GuiMusicList, GuiMusicListContext,
    GuiMusicTrackFrame, GuiMusicTrackTotalFrame, album_pills, artist_page_pills, gui_album_row_id,
    gui_artist_row_id,
};
pub use self::podcasts::resolve as resolve_podcasts;
pub use self::podcasts::resolve_hero as resolve_podcasts_hero;
pub use self::podcasts::{GuiPodcastsDetail, GuiPodcastsHeroFrame, GuiPodcastsList};
pub use self::search::resolve as resolve_search;
pub use self::search::{GuiSearchFrame, GuiSearchRowFrame};
pub use self::shows::resolve as resolve_shows;
pub use self::shows::resolve_hero as resolve_shows_hero;
pub use self::shows::{
    GuiShowsDetail, GuiShowsEpisodeRowFrame, GuiShowsHeroFrame, GuiShowsList, GuiShowsRowFrame,
    GuiShowsSeasonFrame, GuiShowsSeasonPillFrame, GuiShowsSeriesFrame, GuiShowsWorkspaceFrame,
    gui_episode_row_id, gui_season_row_id, gui_series_row_id,
};

/// The neutral Library section (design D6): the shown list's frame and the
/// shown Hero. The per-destination sections still carry the content while the
/// projections land, so this section holds `None` until task 2.12 fills it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiLibrarySection {
    /// The shown list's frame.
    pub list: GuiListFrame,
    /// The shown Hero, `None` while no row is selected.
    pub hero: Option<GuiHeroFrame>,
}

/// One destination tab of the top bar (design D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiLibraryTabFrame {
    /// The tab position the open-destination command takes, where 0 is Home.
    pub position: usize,
    /// The tab's label: the library's display name.
    pub label: String,
}

impl From<GuiLibraryTab> for GuiLibraryTabFrame {
    fn from(tab: GuiLibraryTab) -> Self {
        Self {
            position: tab.position,
            label: tab.label,
        }
    }
}

/// The Library's right-click item menu (the row-menu command): the row the
/// entries are about, and the TUI menu builder's entries in the builder's
/// order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiLibraryRowMenuFrame {
    /// The row's destination identity the command named.
    pub row: crate::gui_core::GuiLibraryMenuRow,
    /// The TUI menu builder's entries for the row.
    pub entries: Vec<GuiMusicMenuEntryFrame>,
}

/// One entry of the picked item's menu, as the window paints it (design D8):
/// the label, the key hint the row menu shows when the entry has one, and the
/// entry's index in the shared builder's order — the index a chosen entry
/// sends back, so a window that paints only some entries still executes
/// the one it painted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiMusicMenuEntryFrame {
    pub label: String,
    pub key_hint: Option<String>,
    pub index: usize,
}

impl From<&crate::gui_core::GuiLibraryRowMenu> for GuiLibraryRowMenuFrame {
    fn from(menu: &crate::gui_core::GuiLibraryRowMenu) -> Self {
        Self {
            row: menu.row.clone(),
            entries: menu
                .entries
                .iter()
                .map(GuiMusicMenuEntryFrame::from)
                .collect(),
        }
    }
}

impl From<&GuiLibraryMenuItem> for GuiMusicMenuEntryFrame {
    fn from(entry: &GuiLibraryMenuItem) -> Self {
        Self {
            label: entry.label.clone(),
            key_hint: entry.key_hint.clone(),
            index: entry.index,
        }
    }
}

impl From<&GuiLibraryArtwork> for GuiArtRef {
    fn from(artwork: &GuiLibraryArtwork) -> Self {
        match artwork {
            GuiLibraryArtwork::Image { key, .. } => Self::Image {
                src: art_url(&card_path(key)),
            },
            GuiLibraryArtwork::Placeholder => Self::Placeholder {
                src: art_url(PLACEHOLDER_PATH),
            },
            GuiLibraryArtwork::Loading => Self::Loading,
        }
    }
}

/// The art one top-level Library row shows (gui-delineated-rows design D4),
/// mirroring `crate::gui_core::GuiRowArt`: the row's cached image and the fit its own
/// pixels ask for, a fetch in flight, a source that gave no image, or a row
/// kind with no art source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiRowArtFrame {
    /// The row's cached image, painted as `src`; `square` says the image shows
    /// whole instead of cover-filling the thumb.
    Image { art: GuiArtRef, square: bool },
    /// The row's image fetch is in flight or awaits its retry.
    Loading,
    /// The row's source answered with no image.
    Missing,
    /// The row's kind declares no art source.
    NoSource,
}

impl From<&GuiRowArt> for GuiRowArtFrame {
    fn from(art: &GuiRowArt) -> Self {
        match art {
            GuiRowArt::Image { key, square } => Self::Image {
                art: GuiArtRef::Image {
                    src: art_url(&card_path(key)),
                },
                square: *square,
            },
            GuiRowArt::Loading => Self::Loading,
            GuiRowArt::Missing => Self::Missing,
            GuiRowArt::NoSource => Self::NoSource,
        }
    }
}

/// The media kind a row without an image shows (design D4), mirroring
/// `crate::gui_core::GuiRowMediaKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiRowMediaKindFrame {
    Audio,
    Video,
}

impl From<GuiRowMediaKind> for GuiRowMediaKindFrame {
    fn from(kind: GuiRowMediaKind) -> Self {
        match kind {
            GuiRowMediaKind::Audio => Self::Audio,
            GuiRowMediaKind::Video => Self::Video,
        }
    }
}

/// One row's neutral thumb frame (design D6): the row's art state with its
/// fit, and the media kind the thumb paints while the row holds no image. The
/// one conversion every destination's row projection reads, so no destination
/// restates which states fall back to the icon.
#[must_use]
pub fn row_thumb_frame(art: &GuiRowArtFrame, media: GuiRowMediaKindFrame) -> GuiRowThumbFrame {
    let media = match media {
        GuiRowMediaKindFrame::Audio => NeutralRowMediaKind::Audio,
        GuiRowMediaKindFrame::Video => NeutralRowMediaKind::Video,
    };
    match art {
        GuiRowArtFrame::Image { art, square } => GuiRowThumbFrame::Image {
            art: art.clone(),
            square: *square,
        },
        GuiRowArtFrame::Loading => GuiRowThumbFrame::Loading,
        GuiRowArtFrame::Missing => GuiRowThumbFrame::Missing(media),
        GuiRowArtFrame::NoSource => GuiRowThumbFrame::NoSource(media),
    }
}

/// One lettered flat list's rows and rail (design D6): the `Heading` row above
/// the first row of each letter, then the row itself, and the A to Z rail
/// anchored on the first row under each letter. The rail is present exactly
/// while a painted row carries a letter, so a date-sorted list paints none.
/// Each row arrives as its sort letter and its neutral frame, so the Audiobooks,
/// Podcasts, and Feeds projections share the heading and rail rule.
#[must_use]
pub fn lettered_list_rows(
    heading_key: &str,
    rows: impl IntoIterator<Item = (Option<char>, GuiListRowFrame)>,
) -> (Vec<GuiListRowFrame>, Option<GuiLettersFrame>) {
    let mut built = Vec::new();
    let mut heading: Option<char> = None;
    let mut letters: Vec<(Option<char>, GuiRowKey)> = Vec::new();
    for (letter, row) in rows {
        if let Some(letter) = letter
            && heading != Some(letter)
        {
            heading = Some(letter);
            built.push(letter_heading_row(heading_key, letter));
        }
        letters.push((letter, row.key.clone()));
        built.push(row);
    }
    let rail = letters
        .iter()
        .any(|(letter, _)| letter.is_some())
        .then(|| GuiLettersFrame {
            letters: GUI_RAIL_LETTERS
                .iter()
                .map(|letter| GuiLetterFrame {
                    letter: *letter,
                    first: letters
                        .iter()
                        .find(|(carried, _)| *carried == Some(*letter))
                        .map(|(_, key)| key.clone()),
                })
                .collect(),
        });
    (built, rail)
}

/// One letter heading of a lettered list: a `Heading` row that paints no press
/// and carries the letter as its title cell.
fn letter_heading_row(heading_key: &str, letter: char) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(format!("{heading_key}:{letter}")),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: letter.to_string(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The Hero artwork's box shape, mirroring `crate::gui_core::GuiArtShape` (the artwork
/// policy's arms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiArtShapeFrame {
    Landscape,
    Square,
    Portrait,
}

impl From<GuiArtShape> for GuiArtShapeFrame {
    fn from(shape: GuiArtShape) -> Self {
        match shape {
            GuiArtShape::Landscape => Self::Landscape,
            GuiArtShape::Square => Self::Square,
            GuiArtShape::Portrait => Self::Portrait,
        }
    }
}
