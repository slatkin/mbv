//! The Queue chooser's entry rows (task 8.3 of `gui-named-queues`; restyled by
//! design D8 of `gui-queue-panel-redesign`): the local Owner's Named queues in
//! queue order, then the connected peer Player owner, each with the marks and
//! the slot count the frame carries, and the rename draft while one is open
//! (spec `gui-queue-chooser` "The chooser lists local queues and connected
//! peers").
//!
//! The window holds no open, cursor, or rename state: the frame's `queueChooser`
//! section carries the core's cursor, the entries, and the draft, and a press
//! forwards like every other pointer event — the core resolves it against the
//! target the entry painted. The dropdown is a child of the switcher's own anchor box, so its
//! leading edge is the switcher's and it drops four pixels under it (design D8).
//! Its card and item chrome are MENU's chooser look, which the target chooser
//! paints too: a queue-row-height entry in the raised fill on the cursor and
//! under the pointer. This module keeps the entry content: the marks, the count,
//! and the rename draft.
//!
//! Each row paints, in the design's order: the shown entry's check, the name —
//! or the name open for edit — then at the trailing end the playing mark, the
//! current queue's dot, or the peer's brand mark, and the queue's slot count in
//! mono last. The check takes the played green, the playing mark the aqua the
//! design gives it, and the count the secondary grey, so a count never reads as
//! a mark. The rename draft paints in place of its entry's label, with the
//! block caret the Queue filter's entry paints, because the core holds the text
//! (design D8).
//!
//! The rows are MENU data ([`chooser_entries`]), not a painter: BAR BASE's
//! switcher paints them in the shared chooser card under its trigger
//! (`bar/popup.rs`), so the dropdown has no card, item, or placement mechanic of
//! its own. The surface that owns the dropdown names each `[data-chooser-entry]`
//! row's act: `QueuePanel` passes one `row_targets` entry per painted row, so a
//! press on an entry sends the act naming the identity the row painted (design
//! D8) and stops at the row, and the core runs the per-target handling without
//! resolving a point.

use dioxus_native::prelude::*;

use crate::bridge::frame::overlay::{GuiOverlayFrame, GuiQueueChooserEntry, GuiQueueChooserRename};
use crate::bridge::layout::{QueueTargetId, RegionTarget};
use crate::window::brand_icons::TargetBrand;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::popup::menu::entry::{
    MenuDraft, MenuEntry, MenuFlag, MenuMark, MenuRowButton, MenuTrail,
};

/// The open Queue chooser's dropdown facts, as the frame's overlay carries
/// them: the core's cursor, the entries in paint order, and the rename draft
/// while one is open. The header's switcher anchor paints the dropdown from
/// these, so the card needs no second match on the overlay.
#[derive(Clone, Debug, PartialEq)]
pub struct QueueChooserMenuState {
    pub cursor: usize,
    pub entries: Vec<GuiQueueChooserEntry>,
    pub renaming: Option<GuiQueueChooserRename>,
}

impl QueueChooserMenuState {
    /// The open chooser's facts, or `None` while another overlay (or none) is
    /// up.
    #[must_use]
    pub fn from_overlay(overlay: Option<&GuiOverlayFrame>) -> Option<Self> {
        match overlay {
            Some(GuiOverlayFrame::QueueChooser {
                cursor,
                entries,
                renaming,
            }) => Some(Self {
                cursor: *cursor,
                entries: entries.clone(),
                renaming: renaming.clone(),
            }),
            _ => None,
        }
    }
}

/// One entry's paint facts: the text it paints, and whether that text is the
/// rename draft's rather than the entry's own label.
struct EntryPaint {
    label: String,
    draft: bool,
    /// Whether the draft's whole text is selected: it paints highlighted and
    /// carries no caret.
    selected: bool,
}

impl EntryPaint {
    /// The facts one entry paints: its label, or the draft's text while its name
    /// is open for edit.
    fn of(entry: &GuiQueueChooserEntry, renaming: Option<&GuiQueueChooserRename>) -> Self {
        let draft = renaming.filter(|draft| Some(draft.queue) == entry.queue);
        Self {
            label: draft.map_or_else(|| entry.label.clone(), |draft| draft.text.clone()),
            draft: draft.is_some(),
            selected: draft.is_some_and(|draft| draft.selected),
        }
    }
}

/// The entry's `data-chooser-entry` value: the local queue's `NamedQueueId::raw`,
/// or `peer` for the connected peer Player owner.
fn entry_key(entry: &GuiQueueChooserEntry) -> String {
    entry
        .queue
        .map_or_else(|| "peer".to_owned(), |raw| raw.to_string())
}

/// The controls one entry paints at its trailing end (spec `gui-queue-chooser`
/// "A row's own controls close and rename its queue"): a local queue carries its
/// own rename and close, in the glyphs, the tooltips, and the Queue header's own
/// control look that the bar held before the row took them. Each control names
/// its own queue in its target, so a press acts on the row the pointer named.
/// The peer entry carries none, because it owns no Named queue.
fn row_buttons(entry: &GuiQueueChooserEntry) -> Vec<MenuRowButton> {
    let Some(raw) = entry.queue else {
        return Vec::new();
    };
    vec![
        MenuRowButton {
            glyph: ControlGlyph::Rename,
            label: "Rename queue".to_owned(),
            target: RegionTarget::Queue(QueueTargetId::QueueChooserEntryRename(raw)),
            disabled: false,
            attrs: vec![Attribute::new("data-chooser-rename", "", None, false)],
        },
        MenuRowButton {
            glyph: ControlGlyph::Close,
            label: "Close queue".to_owned(),
            target: RegionTarget::Queue(QueueTargetId::QueueChooserEntryClose(raw)),
            disabled: !entry.controls.close,
            attrs: vec![Attribute::new("data-chooser-close", "", None, false)],
        },
    ]
}

/// The Queue chooser's rows: one entry per queue in the shared menu card and row,
/// the cursor row filled, the shown entry checked, the current queue dotted, the
/// playing queue marked in aqua, the peer entry brand-marked, each with its slot
/// count, and the rename draft's caret after the text it edits. The rows are
/// MENU data; BAR BASE's switcher paints them under its trigger (`bar/popup.rs`).
#[must_use]
pub fn chooser_entries(state: &QueueChooserMenuState) -> Vec<MenuEntry> {
    state
        .entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let paint = EntryPaint::of(entry, state.renaming.as_ref());
            let mut trails = Vec::new();
            if entry.playing {
                trails.push(MenuTrail::Playing);
            } else if entry.current {
                trails.push(MenuTrail::Current);
            }
            // The peer entry's own mark: a peer owns no Named queue, so it
            // trails with the direct-peer brand icon the playback-target
            // chooser paints for it.
            if entry.queue.is_none() {
                trails.push(MenuTrail::Brand(TargetBrand::DirectPeer));
            }
            MenuEntry {
                label: entry.label.clone(),
                key: Some(entry_key(entry)),
                mark: Some(MenuMark::Check(entry.shown)),
                // The shown fact rides the mark's box, as the pre-MENU row
                // carried it: the window's tests and the entry's paint read it.
                mark_attrs: vec![Attribute::new(
                    "data-chooser-shown",
                    entry.shown.to_string(),
                    None,
                    false,
                )],
                trails,
                shortcut: Some(entry.len.to_string()),
                draft: paint.draft.then_some(MenuDraft {
                    text: paint.label,
                    selected: paint.selected,
                }),
                flags: if index == state.cursor {
                    vec![MenuFlag::Current]
                } else {
                    Vec::new()
                },
                buttons: row_buttons(entry),
                ..MenuEntry::default()
            }
        })
        .collect()
}
