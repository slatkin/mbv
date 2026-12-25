//! The book the reader has open (change `add-opds-ebook-reader`, design D4,
//! D8): the Read action's download, the bytes the window projects into the
//! reader's mount, and the position the reading reports under that book's
//! identity.
//!
//! One window holds one open book: opening another replaces the bytes a reader
//! paints, and closing drops them, so a report that arrives after the close
//! names no book and records nothing.

use crate::app::App;
use crate::app::state::opds_library::{OpdsReaderBook, OpdsReadingPosition};
use mbv_opds::{BookFormat, LocalProgress, OpdsError};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

impl App {
    /// Open the catalog book `book_id` in `format` for reading (design D4):
    /// the download from the book cache or the acquisition link the feed
    /// advertises, and the bytes a reader paints.
    ///
    /// The book's `KOReader` partial MD5 is measured from the cached file, so
    /// every position the reading records uploads under the document identity
    /// `KOSync` syncs by.
    ///
    /// # Errors
    ///
    /// Returns the download's or the file read's failure. A failed open leaves
    /// the book already open as it was, so a second Read that cannot download
    /// never blanks the reader it would replace.
    pub fn open_opds_reader_book(
        &mut self,
        book_id: &str,
        format: BookFormat,
    ) -> Result<(), OpdsError> {
        let path = self.download_opds_book(book_id, format)?;
        let bytes = std::fs::read(&path)?;
        let title = self
            .opds_browse_feed()
            .and_then(|feed| feed.books.iter().find(|book| book.id == book_id))
            .map_or_else(|| book_id.to_owned(), |book| book.title.clone());
        let partial_md5 = mbv_opds::koreader_partial_md5(&path)?;
        self.opds_library.reader = Some(OpdsReaderBook {
            book_id: book_id.to_owned(),
            title,
            format,
            bytes: Arc::new(bytes),
            partial_md5,
        });
        Ok(())
    }

    /// Close the book the reader has open (design D4): its bytes go, and a
    /// position reported after this records nothing.
    pub fn close_opds_reader_book(&mut self) {
        self.opds_library.reader = None;
    }

    /// The book the reader has open, `None` while the window has opened none.
    #[must_use]
    pub fn opds_reader_book(&self) -> Option<&OpdsReaderBook> {
        self.opds_library.reader.as_ref()
    }

    /// Record the position a reader reported for the book it has open (design
    /// D8): the local document carries it at once, and its `KOSync` upload
    /// waits for the idle window.
    ///
    /// A report that names no open book records nothing, so a frame the window
    /// sent as the reader closed never records a position for a book that is
    /// gone.
    pub fn record_opds_reader_position(&mut self, position: OpdsReadingPosition, percentage: f64) {
        let Some(open) = self.opds_library.reader.as_ref() else {
            return;
        };
        let book_id = open.book_id.clone();
        let format = open.format;
        let record = LocalProgress {
            partial_md5: open.partial_md5.clone(),
            percentage: percentage.clamp(0.0, 1.0),
            epub_spine_idx: position.spine_idx().map(|idx| idx as u64),
            epub_scroll_fraction: position.scroll_fraction(),
            page_index: position.page_index().map(|idx| idx as u64),
            updated_at_unix: unix_now(),
        };
        self.record_opds_reading_progress(&book_id, format, &record, Instant::now());
    }
}

/// The instant this device recorded a position, in Unix seconds: the stamp
/// `KOSync` settles which of two records is newer by.
fn unix_now() -> i64 {
    let Ok(since) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return 0;
    };
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}
