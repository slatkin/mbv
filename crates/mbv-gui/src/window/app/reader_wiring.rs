//! The reader's mount in the window (design D5, D7 of
//! `add-opds-ebook-reader`): the book the window has open and the `[reader]`
//! settings the reader paints it with, in one value the Read action writes as
//! it opens a book.
//!
//! The mount lives here rather than in `app.rs` because the root only reads it:
//! the Library panel's slot paints the reader for it, and a window with no book
//! open keeps the slot's own empty box.

use dioxus_native::prelude::*;

use crate::window::components::reader::ReaderMount;

/// The window's reader mount, `None` until a book opens.
pub(super) fn use_reader_mount() -> Signal<Option<ReaderMount>> {
    use_signal(|| None::<ReaderMount>)
}
