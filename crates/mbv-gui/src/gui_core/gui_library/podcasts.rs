//! The GUI Library's Podcasts data path (add-gui-library-panel design D12,
//! row 10.1; change `podcasts-grouped-tree-view` design D4; change
//! `library-summary-panel` design D4): the open show band and the picks the
//! core owns for one podcast library, and the open and refresh writes that
//! commit the detail scope the bounded fan-out reads.
//!
//! The show catalog and the
//! per-show episodes already land App-side: the shared startup's show-list
//! chain pages into the browse state, and the bounded fan-out caches each
//! show's episodes. So this module names the open band and triggers the
//! loads the TUI's own loaders run. The TUI never reads any of it.
//!
//! The summary panel's `Recent` card always paints, so a Podcasts library
//! needs every subscribed show's episodes whether or not a band is open: every
//! write commits the all-shows scope, and no App-side step changes it back. The
//! GUI Client is the detail scope's one writer (change
//! `unify-tree-group-state-and-podcast-keys` design D4).

use mbv_ui_model::audiobookshelf_browse::{AudiobookshelfBrowseKind, PodcastDetailScope};
use mbv_ui_model::feed::IncomingWindow;
use mbv_ui_msg::PodcastEpisodeTarget;

use super::ensure::catalog_unloaded;
use super::launch::destinations::destination_identity;
use super::launch::podcasts::{PodcastTree, show_catalog_pending, show_listed};
use super::pick::Pick;
use super::podcasts_projection::keys::{PodcastGroupKey, PodcastRowKey};
use super::tabs::GuiDestinationKind;
use super::tree_group::{OpenGroups, TreeGroupKind};

use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// The GUI Library's Podcasts selection (row 10.1): the branch-scoped row key
/// the painted surface shows as picked and the episode the Hero shows. The
/// list's sort lives in the list-sort store, and the open show band lives
/// beside this store (`GuiClientState::podcast_open_groups`), so a closed tree
/// and an open band are one fact.
///
/// The row key is the row's own key, so selecting an episode under a show band
/// highlights that row and selecting it on the summary panel's `Recent` card
/// highlights that card, and a picked row the painted surface no longer holds
/// stays stored while that surface hides it, so it returns when its row does
/// ([`Pick`]). The episode
/// is named by the provider's stable `(library_item_id, episode_id)` identity
/// — the identity the progress map and the queue-item resolver use — because
/// an episode id alone names no row across shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct GuiPodcastsSelection {
    /// The row the list paints as picked: the tree row's branch-scoped key.
    pub(crate) picked_row: Pick<String>,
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
    /// and the Hero describes its episode. A string that names no episode row is
    /// a stale frame's row and changes nothing.
    pub(in crate::gui_core::gui_library) fn select_gui_podcast_row(
        &mut self,
        lib_idx: usize,
        row: &str,
    ) {
        let Ok(row_key) = row.parse::<PodcastRowKey>() else {
            super::log_stale_library_item("podcastSelect", row);
            return;
        };
        if !select_podcast(&mut self.app, lib_idx, &row_key.episode().target()) {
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
    /// command. A string that names no episode row changes nothing.
    pub(in crate::gui_core::gui_library) fn play_gui_podcast_row(
        &mut self,
        lib_idx: usize,
        item_id: &str,
    ) {
        let Ok(row_key) = item_id.parse::<PodcastRowKey>() else {
            super::log_stale_library_item("podcastPlay", item_id);
            return;
        };
        play_podcast_episode(&mut self.app, lib_idx, &row_key.episode().target());
    }

    /// Add the Podcasts episode a row key names to the queue (design D12, row
    /// 10.1): `a` on the row, ahead of the resolved `before` anchor
    /// (`gui-native-drag-and-drop` design D12). A string that names no episode
    /// row changes nothing.
    pub(in crate::gui_core::gui_library) fn enqueue_gui_podcast_row(
        &mut self,
        lib_idx: usize,
        item_id: &str,
        before: Option<u64>,
    ) {
        let Ok(row_key) = item_id.parse::<PodcastRowKey>() else {
            super::log_stale_library_item("podcastQueue", item_id);
            return;
        };
        enqueue_podcast_episode(&mut self.app, lib_idx, &row_key.episode().target(), before);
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
/// `podcasts-grouped-tree-view` design D4): the user's own open of the show
/// band `show_id`, or every band closed (`None`). It is the one ask that clears
/// the opened band's terminal failure mark, so a show whose episode fetch
/// failed retries on reopening and never on a repaint, and it commits the
/// band's detail scope before running the destination's load pass.
pub(crate) fn open_podcast_group(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    show_id: Option<String>,
) {
    let group = show_id.map(PodcastGroupKey::new);
    commit_group(app, lib_idx, group.as_ref());
    PodcastTree::store(gui, |groups| groups.set(lib_idx, group));
    run_podcast_loads(app, gui, lib_idx);
}

/// Refetch `lib_idx`'s episodes in place (change `podcasts-grouped-tree-view`
/// design D4; change `library-summary-panel` design D4): the header's Refresh
/// action for a Podcasts library. It clears the open band's failure mark — the
/// one retry a failed show gets — and commits the band's scope, so the show
/// catalog's replacement batch refetches the summary panel's `Recent` episodes
/// and the open band's, while every closed band refetches none.
pub(crate) fn refresh_podcast_group(app: &mut App, gui: &mut GuiClientState, lib_idx: usize) {
    commit_group(app, lib_idx, open_group(gui, lib_idx));
    app.audiobookshelf_refresh(false);
}

/// Clear the open band's terminal failure mark and commit the destination's
/// detail scope (change `podcasts-grouped-tree-view` design D4; change
/// `library-summary-panel` design D4): the one write a user open and a Refresh
/// share, so a show whose episode fetch failed retries on either.
fn commit_group(app: &mut App, lib_idx: usize, group: Option<&PodcastGroupKey>) {
    if let Some(opened) = group {
        app.clear_audiobookshelf_detail_failed(lib_idx, Some(opened.show_id()));
    }
    app.set_audiobookshelf_podcast_scope(lib_idx, detail_scope());
}

/// The show band `lib_idx`'s tree has open (change
/// `podcasts-grouped-tree-view` design D4; change
/// `unify-tree-group-state-and-podcast-keys` design D2): `None` while every band
/// is closed, which is how the tree opens. The read borrows the stored band, so
/// it reads the store directly: the kind's `groups` accessor hands its closure a
/// borrow it cannot lend on.
pub(crate) fn open_group(gui: &GuiClientState, lib_idx: usize) -> Option<&PodcastGroupKey> {
    gui.podcast_open_groups.open(lib_idx)
}

/// Commit the destination's detail scope the bounded fan-out reads (change
/// `podcasts-grouped-tree-view` design D4; change `library-summary-panel`
/// design D4): the summary panel's `Recent` card paints every subscribed
/// show's episodes, so the destination needs every listed show's whichever band
/// is open. A show the landed catalog no longer lists closes its own band first
/// (design D2): the scope has one writer (change
/// `unify-tree-group-state-and-podcast-keys` design D4), so the open band, the
/// frame's open seed, and the saved launch entry close here instead of naming a
/// show no row holds.
pub(crate) fn commit_podcast_group_scope(app: &mut App, gui: &mut GuiClientState, lib_idx: usize) {
    let vanished = open_group(gui, lib_idx).is_some_and(|band| {
        !show_listed(app, lib_idx, band.show_id()) && !show_catalog_pending(app, lib_idx)
    });
    if vanished {
        PodcastTree::store(gui, |groups| groups.set(lib_idx, None));
    }
    app.set_audiobookshelf_podcast_scope(lib_idx, detail_scope());
}

/// Close every Podcasts tree as a UI reset leaves it (change
/// `podcasts-grouped-tree-view` design D4): the open bands and the core's
/// committed scopes are one fact, so the reset clears both, and the failure
/// marks go with the open they belong to, so the next open retries. The
/// summary panel's `Recent` scope comes back on the next frame's load pass
/// ([`commit_podcast_group_scope`]).
pub(crate) fn close_podcast_groups(app: &mut App, gui: &mut GuiClientState) {
    PodcastTree::store(gui, OpenGroups::clear);
    for lib_idx in 0..app.audiobookshelf_libraries().len() {
        if !podcast_library(app, lib_idx) {
            continue;
        }
        app.set_audiobookshelf_podcast_scope(lib_idx, PodcastDetailScope::None);
        app.clear_audiobookshelf_detail_failed(lib_idx, None);
    }
}

/// The detail scope a Podcasts destination needs (change
/// `podcasts-grouped-tree-view` design D4; change `library-summary-panel`
/// design D4): every listed show's episodes, because the summary panel's
/// `Recent` card paints them whether or not a band is open, and an open band's
/// episodes are part of that set. A closed band narrows nothing.
const fn detail_scope() -> PodcastDetailScope {
    PodcastDetailScope::AllShows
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

/// The rolling window `lib_idx`'s summary panel `Recent` card covers (change
/// `podcasts-grouped-tree-view` design D3, D4; change `library-summary-panel`
/// design D4): the window its destination's stable identity stores in the one
/// `incoming_windows` table a feed-view library's panel writes too, and the
/// seven-day window for a destination with no entry.
pub(crate) fn podcast_window(app: &App, gui: &GuiClientState, lib_idx: usize) -> IncomingWindow {
    destination_identity(app, GuiDestinationKind::Podcasts { lib_idx })
        .map_or_else(IncomingWindow::default, |identity| {
            gui.incoming_window(&identity)
        })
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
