//! The GUI Library panel's Client-core half (add-gui-library-panel design D2,
//! D5): the semantic commands the window content sends, the public `App` entry
//! that applies each one, the Music collection store beside it, and the Music
//! projection the window content paints. The window content sends intent, and
//! every entry calls the existing `App` action for it. The TUI Client never
//! calls any of them.

mod aggregate;
pub(crate) mod artist_lookup;
mod artwork;
mod audiobooks;
mod audiobooks_projection;
pub(crate) mod client_events;
mod collection;
mod collection_command;
mod command;
mod destination;
mod dispatch;
pub(crate) mod emby;
mod emby_aggregate;
pub(crate) mod emby_feed;
pub(crate) mod emby_projection;
pub(crate) mod ensure;
mod entry_list;
mod favourites;
mod feeds;
mod feeds_projection;
pub(crate) mod find;
mod group;
mod hero_facts;
mod home;
mod item_actions;
mod item_menu;
mod launch;
mod letter_group;
mod library_icon;
mod library_presentation;
mod list_layout;
mod list_notice;
mod list_sort;
pub(crate) mod marks;
pub(crate) mod movies_projection;
mod music;
pub(super) mod neutral_common;
mod opds_projection;
mod pick;
mod played;
pub(crate) mod podcasts;
/// The destinations the GUI presents, as the launch restore and the top bar
/// read them (test seam, change `add-opds-ebook-reader` task 6.2a).
#[cfg(test)]
pub(crate) use self::launch::destinations::presented_destinations as presented_destinations_for_test;
/// The Books destination's section as the projection mints it (test seam,
/// change `add-opds-ebook-reader` task 6.2a): a catalog that cannot present
/// keeps none of the destination's guard, so its placeholder paints only when
/// the projection is read directly.
#[cfg(test)]
pub(crate) use self::opds_projection::section as opds_section_for_test;
/// The destination tabs the Library panel's frame carries (test seam, change
/// `add-opds-ebook-reader` task 6.2a).
#[cfg(test)]
pub(crate) use self::tabs::library_tabs as library_tabs_for_test;
mod podcasts_projection;
mod projection;
mod queued_at;
pub(crate) mod refresh;
mod request;
mod rows_in_view;
mod search;
pub(crate) mod section;
mod shows;
mod shows_aggregate;
pub(crate) mod shows_open_loads;
pub(crate) mod shows_projection;
pub(crate) mod store;
mod summary;
#[cfg(test)]
pub(crate) use self::aggregate::sync_destination_members;
#[cfg(test)]
pub(crate) use self::aggregate::{GuiEmbyDestination, destination_of, emby_destinations, members};
#[cfg(test)]
pub(crate) use self::aggregate::{music_destination_of, music_members, subsonic_destinations};
mod tabs;
pub(crate) mod tree_accordion;
pub(crate) mod tree_group;
mod tv;

pub use self::artwork::{
    GuiLibraryArtwork, GuiRowArt, GuiRowMediaKind, GuiRowSource, artist_rows_in_view_id,
};
pub use self::audiobooks::GuiAudiobooksSelection;
pub use self::audiobooks_projection::{
    GuiAudiobooksChapterRow, GuiAudiobooksHero, GuiAudiobooksProjection, GuiAudiobooksRow,
    GuiAudiobooksWorkspace,
};
pub use self::collection::{
    ALL_KEY, GuiCollectionEntry, GuiCollectionNoun, GuiCollectionSelection, GuiCollectionSet,
    GuiCollectionTarget, GuiCollections, GuiDateOrder, compare_gui_date_order,
};
pub use self::command::{
    GuiGroup, GuiLibraryCommand, GuiRowArtScope, GuiRowDestination, GuiRowVerb,
};
pub use self::dispatch::playing_track_id_for_shell;
pub(crate) use self::emby::GuiEmbyFeedClaim;
pub use self::emby::GuiEmbyLibrarySelection;
pub(crate) use self::emby::GuiEmbyRootItems;
pub(crate) use self::emby::emby_feed_wants_target_in_set;
use self::emby_aggregate::GuiEmbyAggregateCollectionSite;
pub use self::emby_feed::GuiEmbyFeedGroup;
pub use self::emby_projection::{
    GuiEmbyHero, GuiEmbyProjection, GuiEmbyRow, GuiEmbyRowKind, GuiHeroHeart,
};
pub use self::entry_list::{GuiEntryListProjection, GuiEntryRow};
pub(crate) use self::favourites::apply_favourite_change;
#[cfg(test)]
pub(crate) use self::favourites::{FavouritesFetch, favourites_fetch};
use self::feeds::GuiFeedsCollectionSite;
pub use self::feeds::GuiFeedsSelection;
#[cfg(test)]
pub(crate) use self::feeds::{feeds_effective_set, feeds_entries};
#[cfg(test)]
pub(crate) use self::feeds_projection::feeds_projection;
pub use self::feeds_projection::{GuiFeedEntryId, GuiFeedsHero, GuiFeedsProjection, GuiFeedsRow};
pub use self::hero_facts::{
    GuiCastMember, GuiHeroFactLabel, GuiHeroFactRow, GuiHeroFacts, GuiHeroPill,
    hero_facts_abs_book, hero_facts_abs_episode, hero_facts_emby, hero_facts_feed,
    hero_facts_queue, hero_facts_series,
};
pub use self::home::{
    GuiArtShape, GuiHomeHero, GuiHomeItemRow, GuiHomeLibraryTarget, GuiHomeProjection, GuiHomeRow,
    GuiHomeRowId, GuiHomeRowKind,
};
#[cfg(test)]
pub(crate) use self::item_actions::{library_item, music_row_destination};
pub use self::item_menu::{GuiLibraryMenuItem, GuiLibraryMenuRow, GuiLibraryRowMenu};
pub use self::launch::GuiLaunchOpen;
#[cfg(test)]
pub(crate) use self::launch::destinations::presented_destinations;
pub(in crate::gui_core) use self::launch::feed::FeedTree;
pub use self::library_icon::GuiLibraryIcon;
pub(crate) use self::library_icon::{library_icon_key, saved_icon};
#[cfg(test)]
pub(crate) use self::list_layout::list_layout;
pub(crate) use self::list_layout::offered_layout;
#[cfg(test)]
pub(crate) use self::list_layout::summary_row_layout;
pub use self::list_layout::{GuiLayoutList, GuiListLayout};
pub use self::list_sort::{GuiListSort, GuiListSortFrame, GuiSortTarget};
pub(in crate::gui_core) use self::list_sort::{install_by_identity, stored_by_identity};
#[cfg(test)]
pub(crate) use self::list_sort::{list_sort, set_list_sort};
pub use self::marks::GuiPlayheadMarks;
pub use self::music::{GuiMusicArtistPagePick, MusicRowTarget};
pub(crate) use self::played::apply_played_change;

pub(crate) use self::pick::Pick;

#[cfg(test)]
pub(in crate::gui_core) use self::launch::podcasts::PodcastTree;
pub use self::podcasts::GuiPodcastsSelection;
pub(in crate::gui_core) use self::podcasts_projection::keys::PodcastGroupKey;
#[cfg(test)]
pub(in crate::gui_core) use self::podcasts_projection::keys::PodcastRowKey;
pub use self::podcasts_projection::{GuiPodcastEpisodeId, GuiPodcastsHero, GuiPodcastsProjection};
#[cfg(test)]
pub(crate) use self::projection::music_artist_row_art;
pub use self::projection::{
    GuiMusicAlbum, GuiMusicArtist, GuiMusicArtistPage, GuiMusicCollection, GuiMusicHero,
    GuiMusicHeroSubject, GuiMusicProjection, GuiMusicTrack, GuiMusicTrackTotal,
};
pub(crate) use self::request::GuiSectionRequest;
pub(crate) use self::rows_in_view::queue_in_view_row_fetches;
pub(crate) use self::search::GuiSearchStore;
#[cfg(test)]
pub(crate) use self::search::ServiceSearchState;
pub use self::search::{GuiSearchGroup, GuiSearchProjection};
#[cfg(test)]
pub(crate) use self::shows::refetch_shows_new;
pub(crate) use self::shows_open_loads::GuiShowsOpenInView;

/// The collection selector for `target` (test seam): the dropdown's entries
/// and checked state, as the frame builds them. The build itself stays the
/// module's own, so a test reads the same selector the projections read.
#[cfg(test)]
pub(crate) fn collections_for_test(
    app: &mbv_client_core::App,
    gui: &crate::gui_core::gui_client_state::GuiClientState,
    target: GuiCollectionTarget,
) -> GuiCollections {
    self::collection_command::collections(app, gui, target)
}
pub use self::movies_projection::{GuiMoviesSection, GuiMoviesViewMode};
pub use self::shows_projection::{
    GuiShowsEpisodeRow, GuiShowsHero, GuiShowsLetterGroup, GuiShowsProjection, GuiShowsRow,
    GuiShowsSeasonNode, GuiShowsSeasonSection, GuiShowsSection, GuiShowsSeries, GuiShowsWorkspace,
};
pub(crate) use self::store::GuiGroupAlbums;
pub use self::tabs::{GuiDestinationKind, GuiLibraryTab, GuiLibraryTabs, MusicDestination};
#[cfg(test)]
pub(crate) use self::tabs::{
    active_destination as gui_active_destination, library_tabs as gui_library_tabs,
};
pub use self::tv::GuiTvShowsSelection;

/// Log one Library command's ignored receipt: the command's intent arrives,
/// the frame it rode is stale, or the position names no destination the GUI
/// presents.
fn log_ignored_library_command(command: &str, reason: impl std::fmt::Display) {
    tracing::info!(
        name: "gui_library.command.ignored",
        target: "gui_library",
        command,
        reason = %reason,
        "the Library command changed nothing"
    );
}

/// Log the item-named Library command whose item the App's Service data no
/// longer holds (design D2: a stale frame addresses the item it painted or
/// nothing).
fn log_stale_library_item(command: &str, item_id: &str) {
    log_ignored_library_command(
        command,
        format_args!("the item {item_id} is not in the Service data"),
    );
}
