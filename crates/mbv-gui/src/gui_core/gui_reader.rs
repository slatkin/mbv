//! The reader's own commands and its section (change `add-opds-ebook-reader`,
//! design D3, D4, D8): the reading position the window reports, the display
//! preferences its controls change, and the close that drops the open book, and
//! the section the window builds its mount from.
//!
//! The reader never names a book: the core holds the one open book, so a
//! position records against it and a close clears it. A report that arrives
//! after the book closed therefore records nothing, which is what keeps a
//! window that raced its own close from writing a position for a book it no
//! longer shows.

use std::sync::Arc;

use mbv_client_core::OpdsReadingPosition;
use mbv_config::ReaderSettings;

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
    /// The display preferences the reader's font, theme, fit, or zoom controls
    /// changed (design D3): the `[reader]` values the next book and the next
    /// launch read a book at.
    SavePreferences {
        /// The preferences the reader paints with now.
        settings: ReaderSettings,
    },
    /// The reader closed: the core drops the book it has open, so nothing a
    /// reader reports afterwards records.
    Close,
}

impl GuiCore {
    /// The reader's request (design D3, D8): a reported position records
    /// against the open book, a changed preference becomes the `[reader]` table
    /// on disk, and a close drops the book.
    pub fn apply_gui_reader_command(&mut self, command: GuiReaderCommand) {
        match command {
            GuiReaderCommand::ReportProgress {
                position,
                percentage,
            } => self.app.record_opds_reader_position(position, percentage),
            GuiReaderCommand::SavePreferences { settings } => {
                self.app.save_opds_reader_settings(settings);
            }
            GuiReaderCommand::Close => self.app.close_opds_reader_book(),
        }
    }

    /// The reader section's value (design D4, D8): the book the reader has open,
    /// the `[reader]` settings it paints with, and the position its reading
    /// starts at, with the serial of the Read that opened it, or `None` while
    /// it has opened none.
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
            position: self.app.opds_reader_position(),
            read: self.app.opds_reader_serial(),
        })
    }
}
