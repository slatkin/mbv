//! The section batch the Client core sends as one update (design D1 of
//! `gui-change-driven-sections`). Each section is one optional, skip-if-none
//! field of [`GuiSectionBatch`]; a present field is a [`GuiSection`] that
//! carries the section's revision with its value. An absent field means
//! "unchanged". A section whose content can be absent carries an `Option`
//! value, so `null` clears it.
//!
//! The Library section and its row menu ride the batch as two gated sections,
//! built in one Library pass (design D6, D7).

use super::frame::GuiPanelToggles;
use super::frame::chrome::{GuiQueueFooter, GuiStatusBar, GuiToasts};
use super::frame::library::{GuiLibraryRowMenuFrame, GuiLibrarySection};
use super::frame::list::GuiListFrame;
use super::frame::marks::GuiMarksFrame;
use super::frame::overlay::GuiOverlayFrame;
use super::frame::playback::{GuiPlayhead, GuiQueuePlayback};
use super::frame::queue::{GuiQueue, GuiQueueSummary};
use super::frame::reader::GuiReaderFrame;
use super::frame::settings::GuiSettingsFrame;
use super::frame::snapcast::GuiSnapcastFrame;
use super::frame::speaker::GuiSpeakerControl;
use super::frame::theme::GuiTheme;

/// One section's content and the revision it carries (design D1). The window
/// keeps the section in its own store and skips a write whose revision it
/// already holds.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiSection<T> {
    /// The section's revision. It changes whenever the built value differs
    /// from the value built before it.
    pub revision: u64,
    /// The section's value at that revision.
    pub value: T,
}

/// The one update the core sends for a tick (design D1): a present field
/// replaces the window's section at the carried revision, and an absent field
/// leaves the window's section as it is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GuiSectionBatch {
    /// The role-to-colour map.
    pub theme: Option<GuiSection<GuiTheme>>,
    /// The Queue rows inside the viewport, with the cursor, marks, and the
    /// active slot.
    pub queue: Option<GuiSection<GuiQueue>>,
    /// The queue summary: the remaining count, the finish clock, the right
    /// column's mode, and the filter.
    pub summary: Option<GuiSection<GuiQueueSummary>>,
    /// The panel toggles the window picks the layout with, and the UI-reset
    /// counter that resets its interaction stores.
    pub panel: Option<GuiSection<GuiPanelToggles>>,
    /// The open menu or popover, `null` while none is open.
    pub overlay: Option<GuiSection<Option<GuiOverlayFrame>>>,
    /// The transport band's facts, without the playhead facts (design D5:
    /// they ride the `playhead` anchor).
    pub playback: Option<GuiSection<GuiQueuePlayback>>,
    /// The Queue footer's status pills.
    pub footer: Option<GuiSection<GuiQueueFooter>>,
    /// The Status bar projection.
    pub status: Option<GuiSection<GuiStatusBar>>,
    /// The Speaker control's own facts, `local-audio-output` design D8: what
    /// the device part can do here and where the audio plays otherwise. The
    /// Queue header bar's control reads them while its dropdown is closed; the
    /// open dropdown's rows ride the `overlay` section.
    pub speaker: Option<GuiSection<GuiSpeakerControl>>,
    /// The live toasts the window paints as floating cards, oldest first
    /// (design D6 of `gui-floating-toasts`).
    pub toasts: Option<GuiSection<GuiToasts>>,
    /// The Library section: the shown list's frame, the shown Hero, and the
    /// destination tabs, `null` while no destination presents one.
    pub library: Option<GuiSection<Option<GuiLibrarySection>>>,
    /// The right-click item menu the window last opened, `null` while no
    /// destination is active or no row has named an item.
    pub row_menu: Option<GuiSection<Option<GuiLibraryRowMenuFrame>>>,
    /// The Search results' list frame, `null` while the field is closed.
    pub search: Option<GuiSection<Option<GuiListFrame>>>,
    /// The Settings screen, `null` while the screen is closed.
    pub settings: Option<GuiSection<Option<GuiSettingsFrame>>>,
    /// The Playlists screen's list frame, `null` while the screen is closed.
    pub playlists: Option<GuiSection<Option<GuiListFrame>>>,
    /// The Snapcast rows' frame: the Settings screen's Snapcast section and
    /// the top bar's toggle both read it.
    pub snapcast: Option<GuiSection<GuiSnapcastFrame>>,
    /// Every GUI list's marks but the Queue's: the rows a Ctrl or Shift press
    /// and a drag box picked. The Queue carries its own marks inside `queue`.
    pub marks: Option<GuiSection<GuiMarksFrame>>,
    /// The reader's own section (change `add-opds-ebook-reader`, design D4):
    /// the book the reader has open and the `[reader]` settings it paints
    /// with, `null` while the window has opened no book.
    pub reader: Option<GuiSection<Option<GuiReaderFrame>>>,
    /// The playhead anchor (design D5): the position, runtime, paused state,
    /// and active slot at the send, from which the window predicts the
    /// position until the next anchor. The core sends one only on the anchor
    /// rule's triggers, so the field's absence also means "no re-anchor".
    pub playhead: Option<GuiSection<GuiPlayhead>>,
}

impl GuiSectionBatch {
    /// Whether the batch carries no section: a tick that changed nothing sends
    /// no batch (design D2).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
