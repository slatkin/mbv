//! The Queue section: the whole list's rows, and the cursor, marks, and active
//! slot (design D4). A slot id travels as its raw number, as `layout.rs` does.
//! The summary section carries the queue header's chooser facts, tail offset,
//! filter text, and totals.
//!
//! The window owns the Queue's viewport (design D11 of
//! `gui-component-architecture`): the section carries every row the filter
//! keeps, and the window paints its own window over them. The list identities
//! the window mounts and sends its acts by are minted here, beside the rows
//! they name.

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::gui_core::QueueHeaderProjection;
use mbv_client_core::{QueueEndOffsets, QueueSummaryProjection};
use mbv_queue::QueueSlotId;
use mbv_surfaces::queue::{QueueRowDrag, QueueRowInsertion, QueueSurface};
use mbv_text::fuzzy_match::{WordMatcher, word_match_score};
use mbv_ui_model::media_list::{
    ActiveProgress, MediaKind, MediaListRow, MediaListTrailing, MediaSemanticState,
};

/// The Queue section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiQueue {
    /// Every display row of the whole list, in paint order: the summary's
    /// filter narrows them, and the window's own viewport crops them.
    pub rows: Vec<GuiQueueRow>,
    /// The slot under the cursor (`QueueSlotId::raw`), if any.
    pub cursor: Option<u64>,
    /// The slots marked for a bulk action (`QueueSlotId::raw`).
    pub marks: Vec<u64>,
    /// The slot that carries the now-playing marker: the playing slot, or the
    /// pending selection while the owner confirms it. It can lie outside the
    /// viewport, so it is read from every row, not from `rows`.
    pub active: Option<u64>,
    /// The row the pointer rests on (the canvas row hover,
    /// add-tauri-gui-client row 6.5): the window paints that row's hover
    /// fill. `None` while the pointer rests on no row.
    pub hover: Option<u64>,
    /// The row drag in progress, if any: the drag ghost and insertion line.
    pub drag: Option<GuiQueueDrag>,
}

/// The Queue panel's list identity (design D6): the id the window mounts the
/// QUEUE level with and the id a Queue list act names.
const PANEL_LIST_ID: &str = "queue";

/// The folded queue's list identity (design D6): the panel's folded state
/// paints its own list instance, so it keys its window state separately.
const FOLDED_LIST_ID: &str = "queue-folded";

/// The Queue panel's list identity (design D6): the window sends every Queue
/// list act by this id.
#[must_use]
pub fn queue_list_id() -> GuiListId {
    GuiListId::new(PANEL_LIST_ID)
}

/// The folded queue's list identity (design D6): the window sends every Queue
/// list act of the folded queue by this id.
#[must_use]
pub fn queue_folded_list_id() -> GuiListId {
    GuiListId::new(FOLDED_LIST_ID)
}

/// Whether `id` names the Queue's rows, whichever mount sent the act (design
/// D6): the panel and the folded queue act on one list's rows.
#[must_use]
pub fn is_queue_list(id: &GuiListId) -> bool {
    *id == queue_list_id() || *id == queue_folded_list_id()
}

/// The key of the Queue row of `slot` (design D6): the slot id's raw number,
/// so a list act names the row that paint showed.
#[must_use]
pub fn queue_row_key(slot: QueueSlotId) -> GuiRowKey {
    GuiRowKey::new(slot.raw().to_string())
}

/// The slot a Queue row key names, `None` for a key of any other shape: the
/// resolver's half of the encoding above.
pub(crate) fn queue_row_slot(key: &GuiRowKey) -> Option<QueueSlotId> {
    key.as_str().parse::<u64>().ok().map(QueueSlotId::from_raw)
}

/// The row drag the window paints (add-tauri-gui-client row 6.5, design D5):
/// the dragged row's content as the ghost, the final index the drop would
/// leave it at, and the insertion line's anchor. `None` while no drag runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiQueueDrag {
    /// The dragged slot (`QueueSlotId::raw`).
    pub slot: u64,
    /// The dragged row's content, painted as the drag ghost.
    pub ghost: GuiQueueRow,
    /// The slot's final queue index if the drop applied now.
    pub drop_index: usize,
    /// The insertion line's anchor.
    pub insertion: GuiQueueInsertion,
}

/// One row drag's insertion line (add-tauri-gui-client row 6.5): the row it
/// anchors on and the side it paints. A stable slot anchors it, so the line
/// keeps its place while the rows above it move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiQueueInsertion {
    /// The line paints above this slot's row.
    Before { slot: u64 },
    /// The line paints below this slot's row.
    After { slot: u64 },
}

impl GuiQueueDrag {
    /// Projects the Surface state's drag over the list's rows: the ghost is
    /// the dragged row's own content, so a drag of a row outside the painted
    /// viewport still paints what it moves. `None` when the rows no longer
    /// hold the dragged slot (a content refresh can drop it).
    fn from_surface(queue: &QueueSurface, drag: QueueRowDrag) -> Option<Self> {
        let row = queue.rows().iter().find(
            |row| matches!(row, MediaListRow::Item { target, .. } if *target == drag.slot_id),
        )?;
        let ordinal = queue
            .item_index_of(drag.slot_id)
            .map_or(0, |index| index + 1);
        let ghost = GuiQueueRow::from_painted(row, ordinal);
        Some(Self {
            slot: drag.slot_id.raw(),
            ghost,
            drop_index: drag.drop_index,
            insertion: match drag.insertion {
                QueueRowInsertion::Before(slot_id) => GuiQueueInsertion::Before {
                    slot: slot_id.raw(),
                },
                QueueRowInsertion::After(slot_id) => GuiQueueInsertion::After {
                    slot: slot_id.raw(),
                },
            },
        })
    }
}

impl GuiQueue {
    /// Projects the Queue Surface state: every display row the filter keeps,
    /// in paint order, with the cursor, marks, and active slot. The summary's
    /// filter text narrows the projected rows locally — the library's one
    /// word-local acceptance rule (`mbv-text`) decides what matches, and the
    /// Surface state and the canonical queue stay whole. The window owns the
    /// viewport (design D11), so no row is cropped here.
    #[must_use]
    pub fn from_surface(queue: &QueueSurface, summary: &QueueSummaryProjection) -> Self {
        let rows = queue.rows();
        let filter = summary.filter.as_str();
        let matcher = (!filter.is_empty()).then(WordMatcher::new);
        let kept: Vec<&MediaListRow<QueueSlotId>> = match &matcher {
            // While the filter applies, only matching item rows project; a
            // structural row with no matching children would be noise.
            Some(matcher) => rows
                .iter()
                .filter(|row| row_matches_filter(matcher, row, filter))
                .collect(),
            None => rows.iter().collect(),
        };
        let rows_dto = kept
            .iter()
            .map(|row| {
                // The canvas's row number is the slot's canonical queue
                // position, not its index in the painted viewport: the
                // filter keeps the number a row carried before it.
                let ordinal = row
                    .selectable_target()
                    .and_then(|target| queue.item_index_of(*target))
                    .map_or(0, |index| index + 1);
                GuiQueueRow::from_painted(row, ordinal)
            })
            .collect();
        Self {
            rows: rows_dto,
            cursor: queue.selected_target().map(|id| id.raw()),
            marks: queue.multi_selection().iter().map(|id| id.raw()).collect(),
            // The now-playing marker reads the whole list, filtered view or
            // not: it is the playback fact, not the filter's.
            active: rows.iter().find_map(active_slot),
            hover: queue.hover().map(QueueSlotId::raw),
            drag: queue
                .row_drag()
                .and_then(|drag| GuiQueueDrag::from_surface(queue, drag)),
        }
    }
}

/// Whether one row matches the queue filter: the item's title, or its
/// secondary line when one is present, must accept the query under the
/// library's word-local fuzzy rule. A structural row never matches.
fn row_matches_filter(matcher: &WordMatcher, row: &MediaListRow<QueueSlotId>, query: &str) -> bool {
    match row {
        MediaListRow::Item {
            primary, secondary, ..
        } => {
            word_match_score(matcher, primary, query).is_some()
                || secondary
                    .as_deref()
                    .is_some_and(|text| word_match_score(matcher, text, query).is_some())
        }
        MediaListRow::Heading { .. } | MediaListRow::Spacer => false,
    }
}

/// The slot of a row that carries the now-playing marker.
pub(crate) fn active_slot(row: &MediaListRow<QueueSlotId>) -> Option<u64> {
    match row {
        MediaListRow::Item {
            target,
            semantic_state: MediaSemanticState::NowPlaying { .. },
            ..
        } => Some(target.raw()),
        MediaListRow::Item { .. } | MediaListRow::Heading { .. } | MediaListRow::Spacer => None,
    }
}

/// One display row of the Queue, mirroring `MediaListRow<QueueSlotId>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiQueueRow {
    /// A selectable row for one stable slot.
    Item {
        /// The stable slot (`QueueSlotId::raw`).
        slot: u64,
        /// The row's 1-based position in the queue: the canvas's `01`-style
        /// row number, read from the canonical queue order rather than the
        /// painted viewport, so a scrolled or filtered viewport still numbers
        /// rows by their queue positions.
        ordinal: usize,
        primary: String,
        secondary: Option<String>,
        trailing: Option<GuiTrailing>,
        duration: Option<String>,
        kind: GuiMediaKind,
        state: GuiSemanticState,
    },
    /// A structural heading row.
    Heading { text: String },
    /// A structural spacer row.
    Spacer,
}

/// The queue summary the header and the folded line paint (design D4): the
/// remaining count and the queue's tail offset the folded queue keeps, the
/// Queue chooser facts the header's controls read (design D9 of
/// `gui-named-queues`), the filter text with its caret fact, and the totals
/// the footer shows. Mirrors `QueueSummaryProjection`'s remaining, next-item,
/// total, and filter facts; the tail offset comes from the shown queue's end
/// offsets (design D5), which the window turns into the finish wall clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiQueueSummary {
    /// The rows that do not carry the playhead: the canvas's remaining count
    /// counts every non-playhead row, rows before the playhead included —
    /// the whole queue's slot count while no slot carries the playhead
    /// (align U1.3; the projection's `QueueSummaryProjection::remaining`).
    pub remaining: usize,
    /// The title of the first slot after the playhead (review of
    /// add-tauri-gui-client row 6.6, finding P2): the compact strip's
    /// next-item line. It comes from the queue, not from `GuiQueue::rows`,
    /// because the strip paints no Queue list and its viewport need not hold
    /// the playhead row. `None` while no slot follows the playhead.
    pub next_title: Option<String>,
    /// The shown queue's tail (design D5): the queue's finish as seconds
    /// after the end of the active item, which the window adds to the wall
    /// clock now plus the active item's remaining time. `None` while no slot
    /// carries the playhead or a pending runtime in the chain is unknown.
    pub tail_secs: Option<i64>,
    /// The queue filter's text, which narrows the projected rows locally.
    /// Empty text filters nothing.
    pub filter: String,
    /// Whether the filter's text entry holds the keyboard: the caret fact
    /// the filter control paints.
    pub filter_active: bool,
    /// The shown queue's total time in seconds: every slot's known runtime
    /// added up, which the footer paints at the right of its line. The filter
    /// narrows no total (design D9 of `gui-named-queues`).
    pub total_secs: i64,
    /// Whether a slot of the shown queue has an unknown runtime, so
    /// [`Self::total_secs`] is only a lower bound.
    pub total_partial: bool,
    /// The marked rows' total time in seconds, or `None` while no row of the
    /// shown queue is marked: the footer then shows the queue's total alone.
    pub marked_secs: Option<i64>,
    /// Whether a marked row has an unknown runtime, so [`Self::marked_secs`]
    /// is only a lower bound.
    pub marked_partial: bool,
    /// The Queue chooser facts the header's controls read (design D9 of
    /// `gui-named-queues`). They travel as one group because each of the
    /// header's controls is a function of them: the switcher's label and
    /// count, and the close control's state.
    pub header: GuiQueueHeaderFacts,
}

/// The Queue header's chooser facts for one frame (design D7 of
/// `gui-queue-panel-redesign`, spec `gui-queue-chooser` "The queue header holds
/// the chooser and its controls"): what the header's controls paint. The
/// switcher paints at all times, so these facts carry no entry count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiQueueHeaderFacts {
    /// The name of the shown entry: the switcher's label. Empty while no entry
    /// shows, which the header paints as `Queue`.
    pub shown_name: String,
    /// The shown entry's slot count: the switcher's count chip (design D7 of
    /// `gui-queue-panel-redesign`). The Queue filter narrows no count, so it
    /// counts every slot of the shown queue.
    pub shown_len: usize,
    /// Whether the close control is disabled: the only local queue has no
    /// close (spec `gui-queue-chooser` "The close control closes the shown
    /// entry").
    pub close_disabled: bool,
    /// Whether the rename control is disabled: only a shown local queue has a
    /// name to edit.
    pub rename_disabled: bool,
}

impl GuiQueueSummary {
    /// The summary section from the projection's remaining, next-item, total,
    /// and filter facts, the shown queue's end offsets' tail (design D5), and
    /// the header's chooser facts (design D9 of `gui-named-queues`). Consumes
    /// `summary`: the frame reads it once, so its owned strings move instead
    /// of a second clone.
    #[must_use]
    pub fn build(
        summary: QueueSummaryProjection,
        offsets: &QueueEndOffsets,
        header: &QueueHeaderProjection,
    ) -> Self {
        Self {
            remaining: summary.remaining,
            next_title: summary.next_title,
            tail_secs: offsets.tail,
            filter: summary.filter,
            filter_active: summary.filter_active,
            total_secs: summary.total_secs,
            total_partial: summary.total_partial,
            marked_secs: summary.marked_secs,
            marked_partial: summary.marked_partial,
            header: GuiQueueHeaderFacts {
                shown_name: header.shown_name.clone(),
                shown_len: header.shown_len,
                close_disabled: header.close_disabled,
                rename_disabled: header.rename_disabled,
            },
        }
    }
}

impl GuiQueueRow {
    /// Builds one display row from a `MediaListRow` and its 1-based canonical
    /// queue position (`ordinal`; structural rows ignore it).
    #[must_use]
    pub fn from_painted(row: &MediaListRow<QueueSlotId>, ordinal: usize) -> Self {
        match row {
            MediaListRow::Item {
                target,
                primary,
                secondary,
                trailing,
                duration,
                kind,
                semantic_state,
            } => Self::Item {
                slot: target.raw(),
                ordinal,
                primary: primary.clone(),
                secondary: secondary.clone(),
                trailing: trailing.as_ref().map(GuiTrailing::from),
                duration: duration.clone(),
                kind: GuiMediaKind::from(*kind),
                state: GuiSemanticState::from(semantic_state),
            },
            MediaListRow::Heading { text } => Self::Heading { text: text.clone() },
            MediaListRow::Spacer => Self::Spacer,
        }
    }
}

/// Gutter metadata that a row paints in the right-aligned column, mirroring
/// `MediaListTrailing`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiTrailing {
    /// The release year, publish date, or minutes-precision runtime.
    Gutter(String),
}

impl From<&MediaListTrailing> for GuiTrailing {
    fn from(trailing: &MediaListTrailing) -> Self {
        match trailing {
            MediaListTrailing::Gutter(text) => Self::Gutter(text.clone()),
        }
    }
}

/// Whether a row drills into a container or plays a leaf, mirroring `MediaKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiMediaKind {
    Collection,
    Media,
    /// A music track: exempt from played state, so its row shows no played or
    /// unplayed mark, and its now-playing row still shows the progress ring.
    Music,
}

impl From<MediaKind> for GuiMediaKind {
    fn from(kind: MediaKind) -> Self {
        match kind {
            MediaKind::Collection => Self::Collection,
            MediaKind::Media => Self::Media,
            MediaKind::Music => Self::Music,
        }
    }
}

/// The semantic state of a row, mirroring `MediaSemanticState`. The `state` tag
/// names the state, and `progress` is the bounded percentage where the state
/// carries one. The now-playing state carries no percentage (design D5): the
/// window reads the playhead's played fraction for the row whose slot is the
/// active slot, and only where `tracks_progress` says the item has progress to
/// show — music is a no-progress media type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiSemanticState {
    Ordinary,
    Played,
    Active { progress: Option<u8> },
    NowPlaying { tracks_progress: bool },
}

impl From<&MediaSemanticState> for GuiSemanticState {
    fn from(state: &MediaSemanticState) -> Self {
        match state {
            MediaSemanticState::Ordinary => Self::Ordinary,
            MediaSemanticState::Played => Self::Played,
            MediaSemanticState::Active { progress } => Self::Active {
                progress: progress.map(ActiveProgress::percent),
            },
            MediaSemanticState::NowPlaying { progress } => Self::NowPlaying {
                tracks_progress: progress.is_some(),
            },
        }
    }
}
