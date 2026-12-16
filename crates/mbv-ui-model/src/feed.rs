use mbv_emby_model::EmbyItem;
use mbv_feed::IdleFeedItem;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Instant;

/// Which list the feed home-video group view shows: every video under the
/// library root, or one root folder's videos.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum FeedHomeVideoSelection {
    #[default]
    All,
    Folder(String),
}

/// Which list a caller reads the feed home-video cache with, borrowed: the
/// one `All` list, or one root folder named by its stable id. The owned
/// [`FeedHomeVideoSelection`] is the cache's key; this is its borrowing
/// probe, so a per-frame reader names a target without cloning folder ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedHomeVideoTarget<'a> {
    All,
    Folder(&'a str),
}

/// The rolling window a feed home-video group view's `Incoming` group covers
/// (change `homevideos-grouped-tree-view` design D3): the videos whose added
/// date falls inside the last seven, fourteen, or thirty days.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IncomingWindow {
    /// The last seven days: the window a destination starts on.
    #[default]
    Days7,
    /// The last fourteen days.
    Days14,
    /// The last thirty days.
    Days30,
}

/// The seconds one day covers: the unit [`IncomingWindow`]'s durations count.
const SECONDS_PER_DAY: u64 = 86_400;

impl IncomingWindow {
    /// How many seconds the window covers.
    #[must_use]
    pub fn secs(self) -> u64 {
        match self {
            Self::Days7 => 7 * SECONDS_PER_DAY,
            Self::Days14 => 14 * SECONDS_PER_DAY,
            Self::Days30 => 30 * SECONDS_PER_DAY,
        }
    }

    /// Whether a video added at `added_secs` falls inside the window as the
    /// clock reading `now_secs` measures it (design D3): the age saturates, so
    /// a slightly future-dated server timestamp stays included instead of
    /// underflowing.
    #[must_use]
    pub fn is_within_window(self, now_secs: u64, added_secs: u64) -> bool {
        now_secs.saturating_sub(added_secs) <= self.secs()
    }
}
#[derive(Clone, Debug, Default)]
pub struct FeedHomeVideoState {
    /// The selection whose items the view paints; the key into `items` and
    /// the single source of truth for the highlighted pill. The pill index
    /// derives on demand from the selection's folder position in the counted
    /// folders (0 = All); it is materialized only at the `LibraryPosition`
    /// save/restore boundary.
    pub selection: FeedHomeVideoSelection,
    /// Loaded items per selection: the session cache so pill ping-pong does
    /// not refetch (design D2). The lazy fetch fills one entry per selection.
    pub items: HashMap<FeedHomeVideoSelection, Vec<EmbyItem>>,
    /// Whether the current selection's fetch is still outstanding.
    pub loading: bool,
    /// The selection whose lazy fetch is in flight, `None` when no fetch is
    /// outstanding. Distinguishes a fetch-phase `loading` (an outstanding
    /// spawn, which listing completion must not clear — spec
    /// `feed-home-video-group-view`, "An unloaded selection SHALL show its
    /// loading state until its fetch returns") from the seed/listing-pending
    /// `loading` the listing completion hands off. Set at the fetch spawn,
    /// cleared when that selection's result event lands — applied or
    /// stale-dropped — or when its targeted `FeedHomeVideoSelectionFailed`
    /// event lands, so a user press can retry the failed target.
    pub fetching: Option<FeedHomeVideoSelection>,
    /// Per-root-folder video counts. The count fan-out fills this; pill
    /// membership reads it alongside the root listing. A full refresh clears
    /// it so the next fan-out re-queries every folder. Empty until then.
    pub folder_counts: HashMap<String, usize>,
    /// How many fan-out count queries are still owed a result event. The
    /// spawn records one per folder it queries; every per-folder event —
    /// success or failure — settles one, so zero means the fan-out has
    /// quiesced and the counted row is final. Session memory; never
    /// persisted.
    pub outstanding_counts: usize,
    /// A pill index restored from `LibraryPosition::feed_selected_group` that
    /// still awaits resolution into `selection` against the counted folders
    /// (the pending-selection resolve path). Restore-only session memory:
    /// `LibraryTab::apply_library_position` sets it, and it clears once it
    /// resolves or the user picks a pill. It never drives the painted
    /// highlight, which derives from `selection`.
    pub restored_group: Option<usize>,
    pub video_cursor: usize,
    pub video_scroll: usize,
}

impl FeedHomeVideoState {
    /// Length of the currently selected item list, without cloning it.
    #[must_use]
    pub fn selected_len(&self) -> usize {
        self.items.get(&self.selection).map_or(0, Vec::len)
    }

    /// The loaded items `target` names, through the borrowed probe: `All`'s
    /// own entry, or the folder entry whose id matches. `None` while the
    /// target has no cache entry — the fetch that loads it is still owed.
    #[must_use]
    pub fn items_for(&self, target: FeedHomeVideoTarget<'_>) -> Option<&Vec<EmbyItem>> {
        match target {
            FeedHomeVideoTarget::All => self.items.get(&FeedHomeVideoSelection::All),
            FeedHomeVideoTarget::Folder(id) => self
                .items
                .iter()
                .find(|(selection, _)| {
                    matches!(selection, FeedHomeVideoSelection::Folder(known) if known == id)
                })
                .map(|(_, items)| items),
        }
    }

    /// The pill index to persist at the `LibraryPosition` save boundary: a
    /// still-unresolved restored index saves unchanged (the counted folders
    /// that would resolve it are not loaded yet), otherwise the selection
    /// decides — 0 for All, the folder's counted position plus one otherwise.
    /// A selection whose folder holds no pill (its count vanished) saves as
    /// All: the index it was picked from no longer names a pill.
    #[must_use]
    pub(crate) fn saved_group_index(&self, counted_ids: &[String]) -> usize {
        if let Some(group) = self.restored_group {
            return group;
        }
        match &self.selection {
            FeedHomeVideoSelection::All => 0,
            FeedHomeVideoSelection::Folder(id) => counted_ids
                .iter()
                .position(|counted| counted == id)
                .map_or(0, |pos| pos + 1),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SavePlaylistStage {
    EnterName,
    RenamePlaylist { id: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavePlaylistDialog {
    pub input: String,
    pub stage: SavePlaylistStage,
}

#[derive(Debug)]
pub struct IdleFeed {
    pub items: Vec<IdleFeedItem>,
    pub current_index: usize,
    pub last_rotation: Instant,
    pub last_fetch: Instant,
    pub items_tx: mpsc::Sender<Vec<IdleFeedItem>>,
    pub items_rx: mpsc::Receiver<Vec<IdleFeedItem>>,
}
