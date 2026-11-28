//! The typed readers of the Library sections (`gui-change-driven-sections`
//! design D8, the port of `lib/library/parts.ts`): the `libraryList` and
//! `libraryDetail` stores, narrowed together on the destination's kind. The
//! core builds both parts in one pass, so a list part and its detail part are
//! `None` together.

use crate::bridge::frame::library::{
    GuiAudiobooksDetail, GuiAudiobooksList, GuiDestinationList, GuiEmbyDetail, GuiEmbyList,
    GuiFavouritesList, GuiFeedsDetail, GuiFeedsList, GuiHomeDetail, GuiHomeList, GuiLibraryDetail,
    GuiLibraryList, GuiMusicDetail, GuiMusicList, GuiPodcastsDetail, GuiPodcastsList,
    GuiShowsDetail, GuiShowsList,
};

/// One destination's list part and detail part, narrowed together on the
/// destination's kind: the destination's painters take both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryPair<'a> {
    /// The Music destination's parts.
    Music(&'a GuiMusicList, &'a GuiMusicDetail),
    /// The Home destination's parts.
    Home(&'a GuiHomeList, &'a GuiHomeDetail),
    /// The Shows destination's parts.
    Shows(&'a GuiShowsList, &'a GuiShowsDetail),
    /// The plain Emby-library destination's parts.
    Emby(&'a GuiEmbyList, &'a GuiEmbyDetail),
    /// The Audiobooks destination's parts.
    Audiobooks(&'a GuiAudiobooksList, &'a GuiAudiobooksDetail),
    /// The Podcasts destination's parts.
    Podcasts(&'a GuiPodcastsList, &'a GuiPodcastsDetail),
    /// The Feeds destination's parts.
    Feeds(&'a GuiFeedsList, &'a GuiFeedsDetail),
}

impl<'a> LibraryPair<'a> {
    /// The destination's Favourites list part (emby-favourites design D6), or
    /// `None` while the destination's view is not Favourites: the list the
    /// panel paints in place of the destination's own, with its own pick and
    /// Hero.
    #[must_use]
    pub fn favourites(self) -> Option<&'a GuiFavouritesList> {
        match self {
            Self::Shows(list, _) => list.favourites.as_ref(),
            Self::Emby(list, _) => list.favourites.as_ref(),
            Self::Music(..)
            | Self::Home(..)
            | Self::Audiobooks(..)
            | Self::Podcasts(..)
            | Self::Feeds(..) => None,
        }
    }
}

/// The pair of the two sections' parts, or `None` while either is absent or
/// the two name different destinations.
#[must_use]
pub fn library_pair<'a>(
    list: Option<&'a GuiLibraryList>,
    detail: Option<&'a GuiLibraryDetail>,
) -> Option<LibraryPair<'a>> {
    let (Some(list), Some(detail)) = (list, detail) else {
        return None;
    };
    match (&list.destination, detail) {
        (GuiDestinationList::Music(list), GuiLibraryDetail::Music(detail)) => {
            Some(LibraryPair::Music(list, detail))
        }
        (GuiDestinationList::Home(list), GuiLibraryDetail::Home(detail)) => {
            Some(LibraryPair::Home(list, detail))
        }
        (GuiDestinationList::Shows(list), GuiLibraryDetail::Shows(detail)) => {
            Some(LibraryPair::Shows(list, detail))
        }
        (GuiDestinationList::Emby(list), GuiLibraryDetail::Emby(detail)) => {
            Some(LibraryPair::Emby(list, detail))
        }
        (GuiDestinationList::Audiobooks(list), GuiLibraryDetail::Audiobooks(detail)) => {
            Some(LibraryPair::Audiobooks(list, detail))
        }
        (GuiDestinationList::Podcasts(list), GuiLibraryDetail::Podcasts(detail)) => {
            Some(LibraryPair::Podcasts(list, detail))
        }
        (GuiDestinationList::Feeds(list), GuiLibraryDetail::Feeds(detail)) => {
            Some(LibraryPair::Feeds(list, detail))
        }
        _ => None,
    }
}
