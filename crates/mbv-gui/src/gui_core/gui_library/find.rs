//! Destination-owned "Find in Library" settlement.
//!
//! Translates a resolved domain [`LibraryFindTarget`] from `mbv-client-core`
//! into:
//! 1. The presented destination tab (mapping aggregate members to their lead
//!    and closing any full-slot screen that covers the Library panel),
//! 2. Staged lazy loads for unloaded roots, collections, series details,
//!    seasons, album tracks, homevideo folders, or podcast shows,
//! 3. Destination-local Hero/selection updates, and
//! 4. One [`GuiListReveal`] carrying a monotonic id and the exact painted
//!    [`GuiRowKey`] that the window expands ancestors for and scrolls into view.

mod emby;
mod music;
mod other;
mod shows;

use std::collections::HashSet;

use crate::bridge::frame::list::{GuiListReveal, GuiRowKey};
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;
use mbv_client_core::state::events::LibraryFindTarget;
use mbv_music_model::MusicService;
use mbv_queue::ServiceKind;
use mbv_ui_model::tab_selection::TabSelection;

use super::tabs::{GuiDestinationKind, MusicDestination};

/// A "Find in Library" request awaiting destination data before emitting its
/// [`GuiListReveal`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PendingFind {
    /// Monotonic request id carried onto the settled [`GuiListReveal`].
    pub(crate) id: u64,
    /// The pure domain target to locate.
    pub(crate) target: LibraryFindTarget,
    /// Lazy load keys already triggered for this request, preventing infinite
    /// retry loops when a load fails terminally.
    pub(crate) started_loads: HashSet<String>,
    /// Whether this request's Subsonic disc walk is over: it walked the disc
    /// subfolder up to its album folder, or its parent read failed so the walk
    /// cannot go on (change `expand-global-search-services` row 4.1). One walk
    /// per request, so a folder the server's answer names as its own parent,
    /// and a read that failed, cannot spin the settle.
    pub(crate) disc_parent_walked: bool,
}

/// The settled reveal instruction for the active destination's list frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ActiveListReveal {
    pub(crate) destination: GuiDestinationKind,
    pub(crate) reveal: GuiListReveal,
}

/// Result of attempting to settle a [`PendingFind`] on the current tick.
pub(super) enum FindStep {
    /// Required data is still in flight; keep waiting.
    Waiting,
    /// The target row is ready to paint and reveal in the active list.
    Ready { key: GuiRowKey, expand: bool },
    /// The request is done and names no row: a Feed subscription the
    /// destination landed on holds no entry, so the selection moves to it and
    /// no [`GuiListReveal`] names a row the list cannot paint.
    Settled,
    /// The target cannot be located in a settled catalog; report the error.
    Failed(String),
}

/// The lazy-load key one folder's parent read carries: the disc walk inserts
/// it once per request, and a landing read finds it here to end that walk
/// (change `expand-global-search-services` row 4.1), so the two sites that
/// name the key spell it once.
pub(super) fn disc_parent_load_key(folder_id: &str) -> String {
    format!("disc-parent:{folder_id}")
}

impl GuiCore {
    /// Adopt a newly resolved [`LibraryFindTarget`] from `App`, switch to its
    /// presented destination, close any covering screen, and bump the panel
    /// reveal nonce so Pinned/Mini windows show the Library column.
    pub(crate) fn adopt_pending_library_find(&mut self) {
        let Some(target) = self.app.take_pending_library_find() else {
            return;
        };
        let Some((position, destination)) = resolve_destination(&self.app, &target) else {
            self.app
                .flash_error("Could not find a matching library for this item".to_owned());
            return;
        };
        ensure_member_visible(&mut self.app, &mut self.gui, &target, destination);
        self.close_gui_snapcast();
        self.close_gui_settings();
        self.close_gui_playlists();
        self.app.select_library_tab_without_restore(position);
        self.gui.find_nonce = self.gui.find_nonce.saturating_add(1);
        let id = self.gui.find_nonce;
        self.gui.find_panel_reveal = id;
        self.gui.active_list_reveal = None;
        self.gui.pending_find = Some(PendingFind {
            id,
            target,
            started_loads: HashSet::new(),
            disc_parent_walked: false,
        });
    }

    /// Attempt to settle the pending Find in Library against the active
    /// destination's live state.
    pub(crate) fn settle_pending_find(&mut self, active: GuiDestinationKind) {
        let Some(mut pending) = self.gui.pending_find.take() else {
            return;
        };
        let step = match active {
            GuiDestinationKind::Library { lib_idx } => {
                emby::settle(&mut self.app, &mut self.gui, lib_idx, &mut pending)
            }
            GuiDestinationKind::Shows { lib_idx } => {
                shows::settle(&mut self.app, &mut self.gui, lib_idx, &mut pending)
            }
            GuiDestinationKind::Music { dest } => music::settle(self, dest, &mut pending),
            GuiDestinationKind::Audiobooks { lib_idx } => {
                other::settle_audiobooks(&mut self.app, &mut self.gui, lib_idx, &mut pending)
            }
            GuiDestinationKind::Podcasts { lib_idx } => {
                other::settle_podcasts(&mut self.app, &mut self.gui, lib_idx, &mut pending)
            }
            GuiDestinationKind::Feeds => {
                other::settle_feeds(&self.app, &mut self.gui, &mut pending)
            }
            GuiDestinationKind::Home => FindStep::Failed("Item has no library destination".into()),
            // The Books catalog holds no library item Find in Library can
            // land on (change `add-opds-ebook-reader`, design D4).
            GuiDestinationKind::Books => {
                FindStep::Failed("The Books catalog holds no library item".into())
            }
        };
        match step {
            FindStep::Waiting => {
                self.gui.pending_find = Some(pending);
            }
            FindStep::Ready { key, expand } => {
                self.gui.active_list_reveal = Some(ActiveListReveal {
                    destination: active,
                    reveal: GuiListReveal {
                        id: pending.id,
                        key,
                        expand,
                    },
                });
            }
            FindStep::Settled => {
                self.gui.find_clear_filter_id = self.gui.find_clear_filter_id.saturating_add(1);
            }
            FindStep::Failed(message) => {
                self.app.flash_error(message);
            }
        }
    }

    /// Return the active [`GuiListReveal`] when it belongs to `destination`.
    pub(crate) fn active_list_reveal(
        &self,
        destination: GuiDestinationKind,
    ) -> Option<GuiListReveal> {
        self.gui
            .active_list_reveal
            .as_ref()
            .filter(|active| active.destination == destination)
            .map(|active| active.reveal.clone())
    }
}

/// Map a resolved [`LibraryFindTarget`] to its presented tab position and
/// [`GuiDestinationKind`].
fn resolve_destination(
    app: &App,
    target: &LibraryFindTarget,
) -> Option<(usize, GuiDestinationKind)> {
    let sections = app.tab_sections();
    let tail = app.tab_tail();
    match target {
        LibraryFindTarget::EmbyItem { lib_idx, .. }
        | LibraryFindTarget::EmbyHomevideo { lib_idx, .. }
        | LibraryFindTarget::EmbyTv { lib_idx, .. } => {
            let lead = super::aggregate::destination_of(app, *lib_idx)?;
            let kind = super::launch::destinations::emby_destination_kind(app, lead);
            let pos = TabSelection::library(ServiceKind::Emby, lead)
                .to_position_with_counts(&sections, tail);
            Some((pos, kind))
        }
        LibraryFindTarget::Music {
            service, lib_idx, ..
        } => {
            let member = MusicDestination {
                service: *service,
                lib_idx: *lib_idx,
            };
            let dest = super::aggregate::music_destination_of(app, member);
            let ungrouped_emby = match *service {
                MusicService::Emby => !app.is_grouped_music_library(dest.lib_idx),
                MusicService::Subsonic | MusicService::Filesystem => false,
            };
            if ungrouped_emby {
                let kind = super::launch::destinations::emby_destination_kind(app, dest.lib_idx);
                let pos = TabSelection::library(ServiceKind::Emby, dest.lib_idx)
                    .to_position_with_counts(&sections, tail);
                return Some((pos, kind));
            }
            let pos = TabSelection::library(dest.service.kind(), dest.lib_idx)
                .to_position_with_counts(&sections, tail);
            Some((pos, GuiDestinationKind::Music { dest }))
        }
        LibraryFindTarget::AudiobookshelfBook { lib_idx, .. } => {
            if !super::audiobooks::abs_book_library(app, *lib_idx) {
                return None;
            }
            let pos = TabSelection::library(ServiceKind::Audiobookshelf, *lib_idx)
                .to_position_with_counts(&sections, tail);
            Some((pos, GuiDestinationKind::Audiobooks { lib_idx: *lib_idx }))
        }
        LibraryFindTarget::AudiobookshelfPodcast { lib_idx, .. } => {
            if !super::podcasts::podcast_library(app, *lib_idx) {
                return None;
            }
            let pos = TabSelection::library(ServiceKind::Audiobookshelf, *lib_idx)
                .to_position_with_counts(&sections, tail);
            Some((pos, GuiDestinationKind::Podcasts { lib_idx: *lib_idx }))
        }
        LibraryFindTarget::FeedEntry { .. } | LibraryFindTarget::FeedSubscription { .. } => {
            let pos = app.feeds_tab_pos()?;
            Some((pos, GuiDestinationKind::Feeds))
        }
    }
}

/// Ensure an aggregate destination's member selector includes the target item's
/// own member library (fixing both non-lead and lead members when the user
/// narrowed the aggregate to another subset).
fn ensure_member_visible(
    app: &mut App,
    gui: &mut GuiClientState,
    target: &LibraryFindTarget,
    destination: GuiDestinationKind,
) {
    let (member, lead) = match (target, destination) {
        (
            LibraryFindTarget::EmbyItem { lib_idx, .. }
            | LibraryFindTarget::EmbyHomevideo { lib_idx, .. },
            GuiDestinationKind::Library { lib_idx: lead },
        )
        | (
            LibraryFindTarget::EmbyTv { lib_idx, .. },
            GuiDestinationKind::Shows { lib_idx: lead },
        ) => (*lib_idx, lead),
        _ => return,
    };
    if !super::emby_aggregate::is_member_aggregate(app, lead) {
        return;
    }
    if member == lead && super::emby_aggregate::checked_members(app, gui, lead).contains(&member) {
        return;
    }
    if let Some(member_id) = app.emby_library_id(member).map(str::to_owned) {
        super::emby_aggregate::install_checked_member(app, gui, lead, member_id);
    }
}
