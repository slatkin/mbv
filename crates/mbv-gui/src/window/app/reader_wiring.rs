//! The reader's place in the window (design D5, D7 of
//! `add-opds-ebook-reader`): the book the window has open and the `[reader]`
//! settings the reader paints it with, in one value the Read action writes as
//! it opens a book.
//!
//! The mount lives here rather than in `app.rs` because the root only reads it:
//! the Library panel's slot paints the reader for it, and a window with no book
//! open keeps the slot's own empty box. The reader's own controls write the two
//! facts back through [`ReaderWindow`], so the toolbar's Back and focus controls
//! act on the window that owns them and the reader holds no second copy.

use dioxus_native::prelude::*;

use super::render::ReaderSlot;
use crate::window::components::reader::ReaderMount;

/// The window's reader mount, `None` until a book opens.
pub(super) fn use_reader_mount() -> Signal<Option<ReaderMount>> {
    use_signal(|| None::<ReaderMount>)
}

/// The reader's own window state, in context while the window paints it (design
/// D7): the slot the reader holds and the book it shows, so the reader's toolbar
/// closes the reader and flips the focus mode through the window that owns both.
#[derive(Debug, Clone, Copy)]
pub(super) struct ReaderWindow {
    /// The reader's place in the Library panel's slot.
    slot: Signal<ReaderSlot>,
    /// The book the reader paints.
    mount: Signal<Option<ReaderMount>>,
}

impl ReaderWindow {
    /// Closes the reader: the slot returns to the destination behind it and the
    /// book stops painting, so the window shows the Books destination again
    /// (design D7).
    pub(super) fn close(&mut self) {
        self.slot.set(ReaderSlot::default());
        self.mount.set(None);
    }

    /// Writes the focus mode the reader's focus control asked for, which
    /// collapses the Queue column and fills the window with the reader, or
    /// restores the two columns (design D7).
    pub(super) fn set_focus(&mut self, focus_mode: bool) {
        let mut slot = self.slot;
        let current = *slot.peek();
        slot.set(ReaderSlot {
            focus_mode,
            ..current
        });
    }
}

/// Provides [`ReaderWindow`] to the reader's toolbar (design D7): the root holds
/// the slot and the mount, so the reader's own controls resolve both through one
/// handle. A window that provides nothing leaves the controls reporting to no
/// one, which is what a headless test paints.
pub(super) fn provide_reader_window(slot: Signal<ReaderSlot>, mount: Signal<Option<ReaderMount>>) {
    provide_context(ReaderWindow { slot, mount });
}
