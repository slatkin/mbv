//! The reader's own commands and its section (change `add-opds-ebook-reader`,
//! design D4, D8): the reading position the window reports and the close that
//! drops the open book, and the section the window builds its mount from.
//!
//! The reader never names a book: the core holds the one open book, so a
//! position records against it and a close clears it. A report that arrives
//! after the book closed therefore records nothing, which is what keeps a
//! window that raced its own close from writing a position for a book it no
//! longer shows.

use std::sync::Arc;

use mbv_client_core::OpdsReadingPosition;

use crate::bridge::frame::reader::{GuiReaderBook, GuiReaderFrame};
use crate::gui_core::GuiCore;

/// One reader request (design D8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GuiReaderCommand {
    /// The position the reader reached, and how far through the book it is:
    /// the sink the reader's own reports are debounced onto.
    ReportProgress {
        /// Where the reader shows.
        position: OpdsReadingPosition,
        /// How far through the book, `0.0` to `1.0`.
        percentage: f64,
    },
    /// The reader closed: the core drops the book it has open, so nothing a
    /// reader reports afterwards records.
    Close,
}

impl GuiCore {
    /// The reader's request (design D8): a reported position records against
    /// the open book, and a close drops it.
    pub fn apply_gui_reader_command(&mut self, command: GuiReaderCommand) {
        match command {
            GuiReaderCommand::ReportProgress {
                position,
                percentage,
            } => self.app.record_opds_reader_position(position, percentage),
            GuiReaderCommand::Close => self.app.close_opds_reader_book(),
        }
    }

    /// The reader section's value (design D4): the book the reader has open and
    /// the `[reader]` settings it paints with, or `None` while it has opened
    /// none.
    #[must_use]
    pub(crate) fn gui_reader_frame(&self) -> Option<GuiReaderFrame> {
        let book = self.app.opds_reader_book()?;
        Some(GuiReaderFrame {
            book: GuiReaderBook {
                book_id: book.book_id.clone(),
                title: book.title.clone(),
                format: book.format,
                bytes: Arc::clone(&book.bytes),
            },
            settings: self.app.config_snapshot().reader.clamped(),
        })
    }
}
