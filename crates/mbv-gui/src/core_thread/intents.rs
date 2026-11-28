//! The neutral intents' resolution in the core (design D7 of
//! `gui-component-architecture`, task 3.7): one `GuiListIntent` or
//! `GuiHeroIntent` arrives keyed by the list the window painted, and the core
//! runs the destination's own resolver over the frames that paint minted, so
//! the command it applies is exactly the one the window's own press path sends
//! today.
//!
//! The window's act names a list instance and never a destination. The core
//! finds the owner by that identity, which only the shown Library list, the
//! Search results, and the Playlists tree carry, so an act that names no shown
//! list — a repaint that landed between the paint and the press — runs nothing.
//!
//! A Hero act names the list the Hero paints: the destination's own list, or
//! its body list when it paints one. An act that names neither runs nothing,
//! and a Hero act never belongs to the Search results or the Playlists tree,
//! whose bands are no HERO BASE frame.
//!
//! Every resolver is exhaustive over its act type, so the core hides no act
//! behind a wildcard. An act that resolves to nothing is the window's own half
//! of the gesture — a pick, an open node, a menu position (design D11) — or a
//! row a repaint no longer carries.

use crate::bridge::frame::hero::GuiHeroBodyFrame;
use crate::bridge::frame::library::{
    GuiAudiobooksList, GuiDestinationList, GuiEmbyList, GuiFavouritesList,
    GuiFavouritesListContext, GuiFeedsList, GuiLibraryDetail, GuiLibrarySection, GuiMusicDetail,
    GuiMusicList, GuiMusicListContext, GuiPodcastsList, GuiShowsList, resolve_audiobooks,
    resolve_audiobooks_hero, resolve_emby, resolve_emby_hero, resolve_favourites,
    resolve_favourites_hero, resolve_feeds, resolve_feeds_hero, resolve_home, resolve_home_hero,
    resolve_music, resolve_music_hero, resolve_podcasts, resolve_podcasts_hero, resolve_search,
    resolve_shows, resolve_shows_hero,
};
use crate::bridge::frame::list::GuiListId;
use crate::bridge::frame::playlists::resolve as resolve_playlists;
use crate::bridge::intent::{GuiHeroAct, GuiHeroIntent, GuiListAct, GuiListIntent};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::GuiDestinationKind;
use crate::sections::PaintedFrames;

/// The command a neutral list act runs (design D7): the Library panel's, or
/// the Playlists screen's, in the core's own command types, so the thread
/// applies it through the path the window's command takes today.
pub(super) enum ResolvedCommand {
    /// A command the Library panel applies, exactly as the window's own
    /// `library` command applies today.
    Library(crate::gui_core::GuiLibraryCommand),
    /// A command the Playlists screen applies, exactly as the window's own
    /// `playlists` command applies today.
    Playlists(crate::gui_core::GuiPlaylistsCommand),
}

/// The command one list intent runs, or `None` while it runs no core command
/// (design D7).
///
/// `open_albums` is the Music tree's last open-albums-in-view report
/// (`gui-component-architecture`), which a Refresh act names.
pub(super) fn resolve_list(
    painted: &PaintedFrames<'_>,
    intent: &GuiListIntent,
    open_albums: &[String],
) -> Option<ResolvedCommand> {
    if let Some(section) = painted.library
        && section.list.id == intent.list
    {
        return library_list(painted, &intent.act, open_albums)
            .map(|command| ResolvedCommand::Library(command.into()));
    }
    if let Some(frame) = painted.search
        && frame.list_id() == intent.list
    {
        return resolve_search(frame, &intent.act)
            .map(|command| ResolvedCommand::Library(command.into()));
    }
    if let Some(frame) = painted.playlists
        && frame.list_id() == intent.list
    {
        return resolve_playlists(frame, &intent.act)
            .map(|command| ResolvedCommand::Playlists(crate::bridge::playlists::neutral(command)));
    }
    None
}

/// The command one Hero intent runs, or `None` while it runs no core command
/// (design D7).
pub(super) fn resolve_hero(
    painted: &PaintedFrames<'_>,
    intent: &GuiHeroIntent,
) -> Option<crate::gui_core::GuiLibraryCommand> {
    let section = painted.library?;
    if !paints_hero_list(section, &intent.list) {
        return None;
    }
    library_hero(painted, &intent.act).map(Into::into)
}

/// Whether the Hero intent names a list the shown Hero paints (design D7): the
/// destination's own list, or its body list when it paints one.
fn paints_hero_list(section: &GuiLibrarySection, list: &GuiListId) -> bool {
    if section.list.id == *list {
        return true;
    }
    match section.hero.as_ref().map(|hero| &hero.body) {
        Some(GuiHeroBodyFrame::Workspace(body)) => body.id == *list,
        Some(GuiHeroBodyFrame::None) | None => false,
    }
}

/// The command one list act runs over the shown destination's list (design
/// D7): the resolver of the destination the painted list part belongs to.
fn library_list(
    painted: &PaintedFrames<'_>,
    act: &GuiListAct,
    open_albums: &[String],
) -> Option<GuiLibraryCommand> {
    match painted.list? {
        GuiDestinationList::Music(list) => {
            resolve_music(&music_context(list, painted.detail, open_albums), act)
        }
        GuiDestinationList::Home(list) => resolve_home(list, act),
        GuiDestinationList::Shows(list) => shows_list(list, act),
        GuiDestinationList::Emby(list) => emby_list(list, act),
        GuiDestinationList::Audiobooks(list) => resolve_audiobooks(list, act),
        GuiDestinationList::Podcasts(list) => resolve_podcasts(list, act),
        GuiDestinationList::Feeds(list) => resolve_feeds(list, act),
    }
}

/// The Music list's resolver input (task 3.1): the painted list, the detail
/// the same pass minted, and the open album rows in view the tree last
/// reported (`gui-component-architecture`).
fn music_context<'a>(
    list: &'a GuiMusicList,
    detail: Option<&'a GuiLibraryDetail>,
    open_albums: &'a [String],
) -> GuiMusicListContext<'a> {
    GuiMusicListContext {
        list,
        detail: music_detail(detail),
        open_albums_in_view: open_albums,
    }
}

/// The Music detail the same pass minted, `None` while the held detail belongs
/// to another destination: one pass mints both parts, so the two agree.
fn music_detail(detail: Option<&GuiLibraryDetail>) -> Option<&GuiMusicDetail> {
    if let Some(GuiLibraryDetail::Music(detail)) = detail {
        Some(detail)
    } else {
        None
    }
}

/// The Shows list's acts (task 3.2): a favourites view paints the shared
/// Favourites list, whose rows resolve for every destination that paints it.
fn shows_list(list: &GuiShowsList, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    if list.view.is_favourites_view() {
        return favourites_list(
            list.favourites.as_ref(),
            list.lib_idx,
            GuiDestinationKind::Shows {
                lib_idx: list.lib_idx,
            },
            act,
        );
    }
    resolve_shows(list, act)
}

/// The plain Emby library's acts (task 3.3): its favourites view paints the
/// shared Favourites list.
fn emby_list(list: &GuiEmbyList, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    if list.view.is_favourites_view() {
        return favourites_list(
            list.favourites.as_ref(),
            list.lib_idx,
            GuiDestinationKind::Library {
                lib_idx: list.lib_idx,
            },
            act,
        );
    }
    resolve_emby(list, act)
}

/// The Favourites list's acts (task 3.3): one resolver serves the Shows,
/// Music, and plain Emby destinations that paint the list, and the site decides
/// only what its view dropdown offers.
fn favourites_list(
    list: Option<&GuiFavouritesList>,
    lib_idx: usize,
    destination: GuiDestinationKind,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    let list = list?;
    resolve_favourites(
        &GuiFavouritesListContext {
            list,
            lib_idx,
            destination,
        },
        act,
    )
}

/// The command one Hero act runs over the shown destination's Hero (design
/// D7): the resolver of the destination the painted detail belongs to.
fn library_hero(painted: &PaintedFrames<'_>, act: &GuiHeroAct) -> Option<GuiLibraryCommand> {
    match painted.list? {
        GuiDestinationList::Music(_) => music_hero(painted.detail, act),
        GuiDestinationList::Home(_) => home_hero(painted.detail, act),
        GuiDestinationList::Shows(list) => shows_hero(list, painted.detail, act),
        GuiDestinationList::Emby(list) => emby_hero(list, painted.detail, act),
        GuiDestinationList::Audiobooks(list) => audiobooks_hero(list, painted.detail, act),
        GuiDestinationList::Podcasts(list) => podcasts_hero(list, painted.detail, act),
        GuiDestinationList::Feeds(list) => feeds_hero(list, painted.detail, act),
    }
}

/// The Music Hero's acts (task 3.6): the Music Hero paints no favourite heart.
fn music_hero(detail: Option<&GuiLibraryDetail>, act: &GuiHeroAct) -> Option<GuiLibraryCommand> {
    resolve_music_hero(music_detail(detail)?, act)
}

/// The Home Hero's acts (task 3.6): Home's Hero paints no body band.
fn home_hero(detail: Option<&GuiLibraryDetail>, act: &GuiHeroAct) -> Option<GuiLibraryCommand> {
    let Some(GuiLibraryDetail::Home(detail)) = detail else {
        return None;
    };
    resolve_home_hero(detail, act)
}

/// The Shows Hero's acts (task 3.6): a favourites view paints the shared
/// Favourites Hero.
fn shows_hero(
    list: &GuiShowsList,
    detail: Option<&GuiLibraryDetail>,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let Some(GuiLibraryDetail::Shows(detail)) = detail else {
        return None;
    };
    if list.view.is_favourites_view() {
        return resolve_favourites_hero(list.favourites.as_ref()?, act);
    }
    resolve_shows_hero(list, detail, act)
}

/// The plain Emby Hero's acts (task 3.6): its favourites view paints the shared
/// Favourites Hero.
fn emby_hero(
    list: &GuiEmbyList,
    detail: Option<&GuiLibraryDetail>,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let Some(GuiLibraryDetail::Emby(detail)) = detail else {
        return None;
    };
    if list.view.is_favourites_view() {
        return resolve_favourites_hero(list.favourites.as_ref()?, act);
    }
    resolve_emby_hero(list, detail, act)
}

/// The Audiobooks Hero's acts (task 3.6): its chapters are the body band.
fn audiobooks_hero(
    list: &GuiAudiobooksList,
    detail: Option<&GuiLibraryDetail>,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let Some(GuiLibraryDetail::Audiobooks(detail)) = detail else {
        return None;
    };
    resolve_audiobooks_hero(list, detail, act)
}

/// The Podcasts Hero's acts (task 3.6).
fn podcasts_hero(
    list: &GuiPodcastsList,
    detail: Option<&GuiLibraryDetail>,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let Some(GuiLibraryDetail::Podcasts(detail)) = detail else {
        return None;
    };
    resolve_podcasts_hero(list, detail, act)
}

/// The Feeds Hero's acts (task 3.6): its entries are the body band.
fn feeds_hero(
    list: &GuiFeedsList,
    detail: Option<&GuiLibraryDetail>,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let Some(GuiLibraryDetail::Feeds(detail)) = detail else {
        return None;
    };
    resolve_feeds_hero(list, detail, act)
}
