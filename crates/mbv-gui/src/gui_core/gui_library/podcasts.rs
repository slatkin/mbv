//! The GUI Library's Podcasts data path (add-gui-library-panel design D12,
//! row 10.1; change `podcasts-grouped-tree-view` design D4): the open group
//! and the picks the core owns for one podcast library, and the open and
//! refresh writes that commit the group's detail scope.
//!
//! The show catalog and the
//! per-show episodes already land App-side: the shared startup's show-list
//! chain pages into the browse state, and the bounded fan-out caches each
//! show's episodes. So this module names the open group and triggers the
//! loads the TUI's own loaders run. The TUI never reads any of it.

use std::borrow::Cow;

use mbv_ui_model::audiobookshelf_browse::{AudiobookshelfBrowseKind, PodcastDetailScope};
use mbv_ui_model::feed::IncomingWindow;
use mbv_ui_msg::PodcastEpisodeTarget;

use super::collection::{GuiCollectionNoun, GuiCollectionSet};
use super::collection_command::{CollectionRejection, GuiCollectionSite};
use super::ensure::catalog_unloaded;
use super::launch::destinations::destination_identity;
use super::list_sort::{install_by_identity, stored_by_identity};
use super::pick::Pick;
use super::tabs::GuiDestinationKind;

use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// One top-level group of a Podcasts library's tree (change
/// `podcasts-grouped-tree-view` design D4): the library-wide `Incoming`
/// stream, narrowed by its rolling window, or one show's episodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum GuiPodcastGroup {
    /// The library-wide `Incoming` group, narrowed by the rolling window.
    Incoming,
    /// One show's episodes, by the show's provider-native
    /// `library_item_id`.
    Show(String),
}

impl GuiPodcastGroup {
    /// The show whose failure mark the group's open or refresh clears: none for
    /// `Incoming`, whose open retries every listed show.
    fn failed_show_id(&self) -> Option<&str> {
        match self {
            Self::Incoming => None,
            Self::Show(id) => Some(id),
        }
    }
}

/// The GUI Library's Podcasts selection (row 10.1): the branch-scoped row key
/// the list paints as picked and the episode the Hero shows. The list's sort
/// lives in the list-sort store, and the open group lives beside this store
/// (`GuiClientState::podcast_open_groups`), so a closed tree and an open group
/// are one fact.
///
/// The row key is the tree row's own key, so selecting an episode under a show
/// band highlights that row and selecting it under `Incoming` highlights that
/// one, and a picked row the painted list no longer holds stays stored while
/// that list hides it, so it returns when its row does ([`Pick`]). The episode
/// is named by the provider's stable `(library_item_id, episode_id)` identity
/// — the identity the progress map and the queue-item resolver use — because
/// an episode id alone names no row across shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct GuiPodcastsSelection {
    /// The row the list paints as picked: the tree row's branch-scoped key.
    pub(crate) picked_row: Pick<String>,
}

/// The Podcasts destination's collection-command site
/// (gui-collection-dropdown design D5): the destination guard, the show-list
/// staleness rule, the show catalog, and the open install the shared
/// collection path calls. The tree's own open control writes the open group
/// directly ([`open_podcast_group`]); until the dropdown is removed, a press on
/// it names the group to open (change `podcasts-grouped-tree-view` design D4,
/// D6).
pub(super) struct GuiPodcastsCollectionSite(pub(super) usize);

impl GuiCollectionSite for GuiPodcastsCollectionSite {
    fn noun(&self) -> GuiCollectionNoun {
        GuiCollectionNoun::Shows
    }

    fn present(&self, app: &App) -> Option<impl Fn(&str) -> bool> {
        // A show list that holds no show keeps the stored set as it is: it is
        // still landing, and the list is what would name a show stale (row
        // 10.1).
        let state = app.audiobookshelf_browse_state(self.0)?;
        if state.shows.is_empty() {
            return None;
        }
        Some(move |key: &str| state.shows.iter().any(|show| show.library_item_id == key))
    }

    fn scopes(&self, app: &App) -> impl IntoIterator<Item = (String, String)> {
        super::podcasts_projection::podcast_shows(app, self.0)
    }

    fn stored_set<'a>(&self, _gui: &'a GuiClientState) -> &'a GuiCollectionSet {
        // A Podcasts tree keeps no checked set: its open group is the
        // selection, and `effective_set` derives the set the selector paints.
        &GuiCollectionSet::ALL
    }

    fn has_stored_selection(&self, gui: &GuiClientState) -> bool {
        gui.podcast_open_groups.contains_key(&self.0)
    }

    fn effective_set<'a>(
        &self,
        app: &'a App,
        gui: &'a GuiClientState,
    ) -> Cow<'a, GuiCollectionSet> {
        // The open group's set, retained against the landed catalog as the
        // stored one would be: a show the list no longer carries drops, and a
        // set nothing drops reads All.
        let set = collection_set(open_group(gui, self.0));
        Cow::Owned(match self.present(app) {
            Some(present) => set.retain_present(present).into_owned(),
            None => set,
        })
    }

    fn reject_destination(&self, app: &App) -> Option<CollectionRejection> {
        if podcast_library(app, self.0) {
            None
        } else {
            Some(CollectionRejection::Ignored(
                "the destination is no Podcasts library".to_string(),
            ))
        }
    }

    fn reject_key(&self, app: &App, key: &str) -> Option<CollectionRejection> {
        if podcast_show_known(app, self.0, key) {
            None
        } else {
            Some(CollectionRejection::Stale(key.to_string()))
        }
    }

    fn install_set(&self, app: &mut App, gui: &mut GuiClientState, set: GuiCollectionSet) {
        open_podcast_group(app, gui, self.0, group_of_set(&set));
    }
}

/// Whether `lib_idx` names a Podcasts destination (row 10.1): an
/// Audiobookshelf library whose `media_type` resolves to the podcast
/// browse kind. Every GUI Podcasts step's destination guard, and the
/// mirror of the Audiobooks guard: a book library stays Audiobooks.
pub(in crate::gui_core::gui_library) fn podcast_library(app: &App, lib_idx: usize) -> bool {
    app.audiobookshelf_library(lib_idx).is_some_and(|library| {
        AudiobookshelfBrowseKind::from_media_type(&library.media_type)
            == AudiobookshelfBrowseKind::Podcast
    })
}

impl GuiCore {
    /// Open the Podcasts destination `lib_idx` (row 10.1; gui-one-destination-ensure
    /// design D4): the open clears a failed catalog mark, then runs the
    /// destination's load pass. A `lib_idx` that names no podcast library is an
    /// ignored command.
    pub fn gui_podcast_open(&mut self, lib_idx: usize) {
        open_podcast(&mut self.app, &mut self.gui, lib_idx);
    }

    /// Select the Podcasts episode a row key names (design D3, D12): the tree
    /// stores the pressed row's branch-scoped key, so the list marks that row
    /// and the Hero describes its episode. A key that names no episode row is a
    /// stale frame's row and changes nothing.
    pub(in crate::gui_core::gui_library) fn select_gui_podcast_row(
        &mut self,
        lib_idx: usize,
        row: &str,
    ) {
        let Some(episode) = super::podcasts_projection::episode_of_row(row) else {
            super::log_stale_library_item("podcastSelect", row);
            return;
        };
        if !select_podcast(&mut self.app, lib_idx, &episode.target()) {
            return;
        }
        self.gui
            .podcast_libs
            .entry(lib_idx)
            .or_default()
            .picked_row
            .set(row.to_owned());
    }

    /// Play the Podcasts episode a row key names (design D12, row 10.1): Enter
    /// on the row, or the double-click a window sends with this same
    /// command. The row key is the tree's branch-scoped one or the episode's
    /// legacy identity; a string that names no episode changes nothing.
    pub(in crate::gui_core::gui_library) fn play_gui_podcast_row(
        &mut self,
        lib_idx: usize,
        item_id: &str,
    ) {
        let Some(episode) = super::podcasts_projection::episode_of_row(item_id) else {
            super::log_stale_library_item("podcastPlay", item_id);
            return;
        };
        play_podcast_episode(&mut self.app, lib_idx, &episode.target());
    }

    /// Add the Podcasts episode a row key names to the queue (design D12, row
    /// 10.1): `a` on the row, ahead of the resolved `before` anchor
    /// (`gui-native-drag-and-drop` design D12). The row key is the tree's
    /// branch-scoped one or the episode's legacy identity; a string that names
    /// no episode changes nothing.
    pub(in crate::gui_core::gui_library) fn enqueue_gui_podcast_row(
        &mut self,
        lib_idx: usize,
        item_id: &str,
        before: Option<u64>,
    ) {
        let Some(episode) = super::podcasts_projection::episode_of_row(item_id) else {
            super::log_stale_library_item("podcastQueue", item_id);
            return;
        };
        enqueue_podcast_episode(&mut self.app, lib_idx, &episode.target(), before);
    }
}

/// Open the Podcasts destination `lib_idx` (row 10.1): the open clears a failed
/// catalog mark, then runs the destination's one load pass.
pub(in crate::gui_core::gui_library) fn open_podcast(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
) {
    if !podcast_library(app, lib_idx) {
        super::log_ignored_library_command(
            "podcastOpen",
            format_args!("the destination is no Podcasts library"),
        );
        return;
    }
    clear_podcast_catalog_failed(app, lib_idx);
    run_podcast_loads(app, gui, lib_idx);
}

/// The one write the tree's open control takes (change
/// `podcasts-grouped-tree-view` design D4): the user's own open of `group`, or
/// every group closed. It is the one ask that clears the opened group's
/// terminal failure mark, so a show whose episode fetch failed retries on
/// reopening and never on a repaint, and it commits the group's detail scope
/// before running the destination's load pass, so no pass fetches a closed
/// tree's episodes.
pub(crate) fn open_podcast_group(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    group: Option<GuiPodcastGroup>,
) {
    if let Some(failed) = group.as_ref().map(GuiPodcastGroup::failed_show_id) {
        app.clear_audiobookshelf_detail_failed(lib_idx, failed);
    }
    app.set_audiobookshelf_podcast_scope(lib_idx, detail_scope(group.as_ref()));
    gui.podcast_open_groups.insert(lib_idx, group);
    run_podcast_loads(app, gui, lib_idx);
}

/// Refetch `lib_idx`'s open group in place (change `podcasts-grouped-tree-view`
/// design D4): the header's Refresh action for a Podcasts library. It clears
/// the open group's failure marks — the one retry a failed show gets — and
/// commits the group's scope, so the show catalog's replacement batch refetches
/// that group's episodes alone and a closed tree refetches none.
pub(crate) fn refresh_podcast_group(app: &mut App, gui: &mut GuiClientState, lib_idx: usize) {
    let group = open_group(gui, lib_idx);
    if let Some(failed) = group.map(GuiPodcastGroup::failed_show_id) {
        app.clear_audiobookshelf_detail_failed(lib_idx, failed);
    }
    app.set_audiobookshelf_podcast_scope(lib_idx, detail_scope(group));
    app.audiobookshelf_refresh(false);
}

/// The group `lib_idx`'s tree has open (change `podcasts-grouped-tree-view`
/// design D4): `None` while every group is closed, which is how the tree
/// opens.
pub(crate) fn open_group(gui: &GuiClientState, lib_idx: usize) -> Option<&GuiPodcastGroup> {
    gui.podcast_open_groups.get(&lib_idx)?.as_ref()
}

/// Commit the open group's detail scope the bounded fan-out reads (change
/// `podcasts-grouped-tree-view` design D4): a closed tree needs no show's
/// episodes, `Incoming` needs every listed show's, and an open show needs its
/// own. The tree paints closed, so a library nobody has opened a group of yet
/// reads as closed here.
pub(crate) fn commit_podcast_group_scope(app: &mut App, gui: &GuiClientState, lib_idx: usize) {
    app.set_audiobookshelf_podcast_scope(lib_idx, detail_scope(open_group(gui, lib_idx)));
}

/// Start the episode fetches the open group needs (change
/// `podcasts-grouped-tree-view` design D4): the core's bounded fan-out reads
/// the committed scope, so a closed tree starts nothing, one open show starts
/// that show, and `Incoming` starts every listed non-empty show. A tree paints
/// no list of its own, so no shelf fetch runs beside it.
pub(crate) fn ensure_podcast_dependents(app: &mut App, lib_idx: usize) {
    app.start_audiobookshelf_podcast_fan_out(lib_idx);
}

/// The detail scope the open group `group` needs (change
/// `podcasts-grouped-tree-view` design D4): one value covers every tree shape.
fn detail_scope(group: Option<&GuiPodcastGroup>) -> PodcastDetailScope {
    match group {
        None => PodcastDetailScope::None,
        Some(GuiPodcastGroup::Incoming) => PodcastDetailScope::AllShows,
        Some(GuiPodcastGroup::Show(id)) => PodcastDetailScope::Show(id.clone()),
    }
}

/// The checked set `group` paints in the collection selector, for the reads
/// the flat projection makes until its tree replaces them (change
/// `podcasts-grouped-tree-view` design D4, D6): one open show is that checked
/// show, and `Incoming` and a closed tree read All.
fn collection_set(group: Option<&GuiPodcastGroup>) -> GuiCollectionSet {
    match group {
        Some(GuiPodcastGroup::Show(id)) => GuiCollectionSet::Checked(vec![id.clone()]),
        Some(GuiPodcastGroup::Incoming) | None => GuiCollectionSet::ALL,
    }
}

/// The group a checked set names, for the dropdown press the tree replaces
/// (change `podcasts-grouped-tree-view` design D4, D6): one checked show opens
/// that show, and All or several open `Incoming`.
fn group_of_set(set: &GuiCollectionSet) -> Option<GuiPodcastGroup> {
    match set {
        GuiCollectionSet::Checked(keys) if keys.len() == 1 => {
            keys.first().cloned().map(GuiPodcastGroup::Show)
        }
        _ => Some(GuiPodcastGroup::Incoming),
    }
}

/// Run the Podcasts destination's one ordered load pass (gui-one-
/// destination-ensure design D1): the GUI core owns the pass, so a step that
/// holds an `App` hands it to the core.
fn run_podcast_loads(app: &mut App, gui: &mut GuiClientState, lib_idx: usize) {
    let mut core = GuiCore::new(std::mem::replace(app, mbv_client_core::handoff_app()));
    *core.gui_state_mut() = std::mem::take(gui);
    core.ensure_gui_destination(GuiDestinationKind::Podcasts { lib_idx });
    *gui = std::mem::take(core.gui_state_mut());
    *app = core.into_app();
}

/// Select the episode the Hero shows (row 10.1): the episode's own fields and
/// its show's facts are already cached, so no load starts. `false` when the
/// destination holds no such episode, which stores no pick; the caller stores
/// the pressed row itself.
fn select_podcast(app: &mut App, lib_idx: usize, target: &PodcastEpisodeTarget) -> bool {
    if !podcast_library(app, lib_idx) {
        super::log_ignored_library_command(
            "podcastSelect",
            format_args!("the destination is no Podcasts library"),
        );
        return false;
    }
    if !podcast_episode_known(app, lib_idx, target) {
        super::log_stale_library_item("podcastSelect", target.episode_id());
        return false;
    }
    true
}

/// The rolling window `lib_idx`'s `Incoming` band covers (change
/// `podcasts-grouped-tree-view` design D3, D4): the window its destination's
/// stable identity stores, and the seven-day window for a destination with no
/// entry.
pub(crate) fn podcast_window(app: &App, gui: &GuiClientState, lib_idx: usize) -> IncomingWindow {
    destination_identity(app, GuiDestinationKind::Podcasts { lib_idx })
        .and_then(|identity| stored_by_identity(&gui.podcast_windows, &identity))
        .unwrap_or_default()
}

/// Store the rolling window `lib_idx`'s `Incoming` band covers (change
/// `podcasts-grouped-tree-view` design D3, D4): the window saves and restores by
/// the destination's stable identity, as a feed-view library's does, so the
/// launch file names the window across restarts.
pub(crate) fn set_podcast_window(
    app: &App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    window: IncomingWindow,
) {
    let Some(identity) = destination_identity(app, GuiDestinationKind::Podcasts { lib_idx }) else {
        return;
    };
    install_by_identity(&mut gui.podcast_windows, identity, window);
}

/// Whether `lib_idx`'s show catalog is unloaded in a shape a show-list load
/// may start from ([`catalog_unloaded`]).
pub(in crate::gui_core::gui_library) fn podcast_catalog_needs_load(
    app: &App,
    lib_idx: usize,
) -> bool {
    app.audiobookshelf_browse_state(lib_idx)
        .is_some_and(|state| {
            catalog_unloaded(
                state.shows.is_empty(),
                state.total,
                &state.loading_pages,
                state.replacement.is_none(),
                state.error.is_none(),
            )
        })
}

/// Clear the failed mark a user open retries from (design D4, Risks): the
/// loader's failure record is the browse state's `error`.
pub(in crate::gui_core::gui_library) fn clear_podcast_catalog_failed(
    app: &mut App,
    lib_idx: usize,
) {
    app.clear_audiobookshelf_browse_error(lib_idx);
}

/// Play the episode a command names (row 10.1).
pub(in crate::gui_core::gui_library) fn play_podcast_episode(
    app: &mut App,
    lib_idx: usize,
    target: &PodcastEpisodeTarget,
) {
    if app
        .selected_audiobookshelf_queue_item_target(lib_idx, target)
        .is_none()
    {
        super::log_stale_library_item("podcastPlay", target.episode_id());
        return;
    }
    app.play_selected_audiobookshelf_episode_target(lib_idx, target);
}

/// Add the episode a command names to the queue (row 10.1), ahead of the
/// resolved `before` anchor (`gui-native-drag-and-drop` design D12).
pub(in crate::gui_core::gui_library) fn enqueue_podcast_episode(
    app: &mut App,
    lib_idx: usize,
    target: &PodcastEpisodeTarget,
    before: Option<u64>,
) {
    let Some(item) = app.selected_audiobookshelf_queue_item_target(lib_idx, target) else {
        super::log_stale_library_item("podcastQueue", target.episode_id());
        return;
    };
    if !app.can_admit_audiobookshelf() {
        super::audiobooks::flash_abs_owner_unavailable(app);
        return;
    }
    let _ = app.submit_queue_item(item, false, before);
}

/// The effective selection the list and the pill row paint (row 10.1;
/// gui-collection-dropdown design D1).
pub(crate) fn podcast_effective_set<'a>(
    app: &'a App,
    gui: &'a GuiClientState,
    lib_idx: usize,
) -> Cow<'a, GuiCollectionSet> {
    GuiPodcastsCollectionSite(lib_idx).effective_set(app, gui)
}

/// Whether the published show list can still name `show_id` (row 10.1): a
/// list that holds no show admits the press, and a loaded list admits only a
/// show it carries.
fn podcast_show_known(app: &App, lib_idx: usize, show_id: &str) -> bool {
    let Some(state) = app.audiobookshelf_browse_state(lib_idx) else {
        return false;
    };
    state.shows.is_empty()
        || state
            .shows
            .iter()
            .any(|show| show.library_item_id == show_id)
}

/// Whether the published per-show cache can still name `target` (row 10.1): a
/// cache that holds no episode admits the pick, and a landed cache admits only
/// an episode it carries.
fn podcast_episode_known(app: &App, lib_idx: usize, target: &PodcastEpisodeTarget) -> bool {
    let Some(state) = app.audiobookshelf_browse_state(lib_idx) else {
        return false;
    };
    state.detail_cache.is_empty()
        || state
            .episode_by_identity(target.library_item_id(), target.episode_id())
            .is_some()
}
