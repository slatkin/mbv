//! The Queue chooser's dropdown (task 8.3 of `gui-named-queues`; restyled by
//! design D8 of `gui-queue-panel-redesign`): the local Owner's Named queues in
//! queue order, then the connected peer Player owner, each with the marks and
//! the slot count the frame carries, and the rename draft while one is open
//! (spec `gui-queue-chooser` "The chooser lists local queues and connected
//! peers").
//!
//! The window holds no open, cursor, or rename state: the frame's `queueChooser`
//! section carries the core's cursor, the entries, and the draft, and a press
//! forwards like every other pointer event — the core resolves it against the
//! hit map. The dropdown is a child of the switcher's own anchor box, so its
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
//! The component is presentation-only. The surface that owns the dropdown marks
//! its `[data-chooser-entry]` rows: `QueuePanel` passes one closure per painted
//! row, from its region set's `mark_over` at the dropdown's position in its
//! `rsx`, so the entries report under the panel's overlay key, after the queue's
//! regions in the merged report, and win the hit map where the dropdown paints
//! over a queue row beneath it (the hit map's last push wins). Reporting from
//! the owner, not from this child's mount effect, keeps that order even when
//! the first painted frame already carries the open chooser: a child's mount
//! effect runs before the parent's, so a child-held key would land first and
//! the entries would lose to the regions beneath them. `QueuePanel` builds the
//! card and mounts it in the header's switcher anchor, which changes nothing
//! about that order: the key belongs to the panel, not to where the card mounts.

use dioxus_native::prelude::*;

use crate::bridge::frame::overlay::{GuiOverlayFrame, GuiQueueChooserEntry, GuiQueueChooserRename};
use crate::window::brand_icons::TargetBrand;
use crate::window::components::popup::menu::entry::{
    MenuDraft, MenuEntry, MenuFlag, MenuMark, MenuTrail,
};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::layout::region_set::MarkHandler;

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

/// The props of the Queue chooser's dropdown: the core's cursor, the frame's
/// entries in paint order, the rename draft while one is open, and the marks of
/// the rows the panel's entry regions read.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct QueueChooserMenuProps {
    /// The core's cursor row.
    pub cursor: usize,
    /// The entries the frame carries: local queues in queue order, then the
    /// peer.
    pub entries: Vec<GuiQueueChooserEntry>,
    /// The rename draft, while a name is open for edit.
    pub renaming: Option<GuiQueueChooserRename>,
    /// The painted rows' marks, in row order — the closures `QueuePanel`
    /// produced with its region set's `mark_over`. A row takes its own entry.
    pub row_marks: Vec<MarkHandler>,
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

/// The Queue chooser's dropdown: one entry per queue in the shared menu card and
/// row, the cursor row filled, the shown entry checked, the current queue
/// dotted, the playing queue marked in aqua, the peer entry brand-marked, each
/// with its slot count, and the rename draft's caret after the text it edits. It
/// drops four pixels under the switcher with its leading edge on the switcher's
/// (design D8).
#[component]
pub fn QueueChooserMenu(props: QueueChooserMenuProps) -> Element {
    let entries: Vec<MenuEntry> = props
        .entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let paint = EntryPaint::of(entry, props.renaming.as_ref());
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
                flags: if index == props.cursor {
                    vec![MenuFlag::Current]
                } else {
                    Vec::new()
                },
                ..MenuEntry::default()
            }
        })
        .collect();
    rsx! {
        Menu {
            look: MenuLook::Chooser,
            label: Some("Queue chooser".to_owned()),
            entries,
            row_marks: props.row_marks,
            attrs: vec![Attribute::new("data-chooser-menu", "queue", None, false)],
        }
    }
}
