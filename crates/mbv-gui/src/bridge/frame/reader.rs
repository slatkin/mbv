//! The reader's section (change `add-opds-ebook-reader`, design D4, D5, D8):
//! the book the reader has open, the `[reader]` settings it paints with, and
//! the position its reading opens at. The window builds the reader's mount from
//! it, and the bytes travel as one shared handle, so a section clone copies a
//! pointer and never a book.

use std::fmt;
use std::sync::Arc;

use mbv_client_core::OpdsReadingPosition;
use mbv_config::ReaderSettings;
use mbv_opds::BookFormat;

/// The reader's section: the open book, the settings the reader paints it with,
/// and where its reading starts. An absent section is a window that has opened
/// no book.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiReaderFrame {
    /// The book the reader has open.
    pub book: GuiReaderBook,
    /// The `[reader]` settings the reader paints with.
    pub settings: ReaderSettings,
    /// The position the open book's reading starts at, once the core settled
    /// this device's record against `KOSync` (design D8).
    pub position: OpdsReadingPosition,
    /// The serial of the Read that opened the book (design D4, fix for PR
    /// #1166): every Read that opens a book takes the next one, so the window
    /// shows the reader again for a Read it has not shown and leaves a screen
    /// that took the slot alone when only the settled position changed.
    pub read: u64,
}

/// The book the reader has open: the identity its reading progress is recorded
/// under, the title the toolbar paints, the format its bytes open as, and the
/// container's own bytes (design D4).
#[derive(Clone)]
pub struct GuiReaderBook {
    /// The book's stable catalog id.
    pub book_id: String,
    /// The title the reader's toolbar paints.
    pub title: String,
    /// The format the bytes open as.
    pub format: BookFormat,
    /// The container's bytes: the core hands the same allocation across every
    /// tick, so a frame the book did not move in compares equal without
    /// reading a byte.
    pub bytes: Arc<Vec<u8>>,
}

impl PartialEq for GuiReaderBook {
    /// The book's identity and the bytes' handle: a book is megabytes, so a
    /// section compare is a few string reads and one pointer compare (design
    /// D4).
    fn eq(&self, other: &Self) -> bool {
        self.book_id == other.book_id
            && self.title == other.title
            && self.format == other.format
            && Arc::ptr_eq(&self.bytes, &other.bytes)
    }
}

impl fmt::Debug for GuiReaderBook {
    /// The identity and the byte count, never the bytes themselves.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GuiReaderBook")
            .field("book_id", &self.book_id)
            .field("title", &self.title)
            .field("format", &self.format)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}
