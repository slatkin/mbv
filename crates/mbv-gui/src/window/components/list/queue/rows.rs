//! QUEUE's rows (design D2, D4, D11): the queue frame's display rows as the
//! base's list rows.
//!
//! One `Root` row per slot carries the slot's stable `QueueSlotId`, its padded
//! queue ordinal in the neutral number cell, its one title line, its duration in
//! the neutral trailing cell, and the level's own cells — the semantic state and
//! the music exemption, which pick the title's look, the ring, and the play
//! mark. The now-playing marker is the row's `playing` fact, so the base's
//! `ActiveRow` mechanic paints it.
//!
//! A queue mints no structural row: the queue surface's rows hold item rows
//! alone. The frame's enum still carries a heading and a spacer, so the level
//! places them rather than dropping data; a structural row has no slot, so its
//! key sits outside the slot range, and no act names it.

use crate::bridge::frame::list::{
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame,
    GuiRowRole,
};
use crate::bridge::frame::queue::{GuiMediaKind, GuiQueue, GuiQueueRow, GuiSemanticState};
use crate::gui_core::GuiListLayout;
use crate::window::components::list::{ListRow, RowMotion};
use mbv_queue::QueueSlotId;

use super::source::QueueCells;

/// The rows one Queue list paints, in paint order (design D4, D11): the
/// frame's display rows, each under the level's own key and cells.
#[must_use]
pub(super) fn painted_rows(queue: &GuiQueue) -> Vec<ListRow<QueueSlotId, QueueCells>> {
    queue
        .rows
        .iter()
        .enumerate()
        .map(|(index, row)| painted_row(row, index))
        .collect()
}

/// One display row as the base's row: an item row names its slot, and a
/// structural row takes the key [`structural_key`] mints.
fn painted_row(row: &GuiQueueRow, index: usize) -> ListRow<QueueSlotId, QueueCells> {
    match row {
        GuiQueueRow::Item {
            slot,
            ordinal,
            primary,
            duration,
            state,
            kind,
            ..
        } => ListRow {
            key: QueueSlotId::from_raw(*slot),
            role: GuiRowRole::Root,
            depth: 0,
            cells: GuiRowCellsFrame {
                number: Some(format!("{ordinal:02}")),
                title: primary.clone(),
                subtitle: None,
                facts: Vec::new(),
                trailing: duration.as_ref().map(|text| GuiMetaSegmentFrame {
                    text: text.clone(),
                    kind: GuiMetaKindFrame::Time,
                }),
            },
            fact_columns: Vec::new(),
            description: None,
            layout: GuiListLayout::Compact,
            play: None,
            playing: matches!(state, GuiSemanticState::NowPlaying { .. }),
            span: None,
            art: None,
            expandable: false,
            // The hovered row's Play control takes the duration's place
            // (design D6 of `gui-row-hover-actions`); the base's slot paints
            // it and sends the row's `Play` act.
            hover_actions: GuiRowActionsFrame {
                actions: vec![GuiRowActionId::Play],
                toggle: false,
            },
            switch: None,
            extra_height: 0.0,
            motion: RowMotion::None,
            tile: None,
            extra: QueueCells {
                slot: QueueSlotId::from_raw(*slot),
                state: state.clone(),
                music: *kind == GuiMediaKind::Music,
            },
        },
        GuiQueueRow::Heading { text } => structural_row(index, GuiRowRole::Heading, text.clone()),
        GuiQueueRow::Spacer => structural_row(index, GuiRowRole::Spacer, String::new()),
    }
}

/// One structural row the level places (design D4): a heading over a group or
/// the gap between two of them, with no cell of its own, no press, and no
/// slot — its key is [`structural_key`]'s.
fn structural_row(
    index: usize,
    role: GuiRowRole,
    title: String,
) -> ListRow<QueueSlotId, QueueCells> {
    ListRow {
        key: structural_key(index),
        role,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title,
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        fact_columns: Vec::new(),
        description: None,
        layout: GuiListLayout::Compact,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
        switch: None,
        extra_height: 0.0,
        motion: RowMotion::None,
        tile: None,
        extra: QueueCells {
            slot: structural_key(index),
            state: GuiSemanticState::Ordinary,
            music: false,
        },
    }
}

/// The key of the structural row at `index`: a queue mints no such row, so it
/// has no slot, and the key counts down from the end of the slot range. No act
/// names a structural row, so the key only places the row.
fn structural_key(index: usize) -> QueueSlotId {
    let offset = u64::from(u32::try_from(index).unwrap_or(u32::MAX));
    QueueSlotId::from_raw(u64::MAX - offset)
}
